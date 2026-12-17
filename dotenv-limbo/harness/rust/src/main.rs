//! Run a dotenv-limbo suite against a Rust parser.

use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::io::{self, Write};

use astral_dotenv::{ParseOptions, UndefinedVariables};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use tempfile::NamedTempFile;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    version: u32,
    testcases: Vec<Testcase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Testcase {
    id: String,
    input_base64: String,
    extensions: Vec<Extension>,
    max_value_bytes: Option<usize>,
    max_total_bytes: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Extension {
    LaxAssignment,
    UndefinedVariables,
}

impl Testcase {
    fn options(&self) -> ParseOptions {
        let mut options = ParseOptions::default();
        for extension in &self.extensions {
            match extension {
                Extension::LaxAssignment => options.lax_assignment = true,
                Extension::UndefinedVariables => {
                    options.undefined_variables = UndefinedVariables::Empty
                }
            }
        }
        if let Some(limit) = self.max_value_bytes {
            options.max_value_bytes = limit;
        }
        if let Some(limit) = self.max_total_bytes {
            options.max_total_bytes = limit;
        }
        options
    }
}

fn parse_astral(case: &Testcase, input: &[u8]) -> Value {
    match astral_dotenv::parse(input, case.options()) {
        Ok(env) => {
            let values: BTreeMap<_, _> = env.iter().map(|(k, v)| (k, v.as_str())).collect();
            json!({"id": case.id, "values": values})
        }
        Err(error) => json!({"id": case.id, "error": error.to_string()}),
    }
}

fn parse_dotenv(case: &Testcase, input: &[u8]) -> Result<Value, Box<dyn Error>> {
    let mut file = NamedTempFile::new()?;
    file.write_all(input)?;

    // dotenv's only non-mutating file API is deprecated.
    #[allow(deprecated)]
    let iter = dotenv::from_path_iter(file.path())?;
    match iter.collect::<Result<BTreeMap<_, _>, _>>() {
        // dotenv reports invalid UTF-8 as an I/O error.
        Err(dotenv::Error::Io(error)) if error.kind() != io::ErrorKind::InvalidData => {
            Err(error.into())
        }
        result => Ok(observation(&case.id, result)),
    }
}

fn observation(id: &str, result: Result<BTreeMap<String, String>, impl Error>) -> Value {
    match result {
        Ok(values) => json!({"id": id, "values": values}),
        Err(error) => json!({"id": id, "error": error.to_string()}),
    }
}

type Parser = fn(&Testcase, &[u8]) -> Result<Value, Box<dyn Error>>;

fn main() -> Result<(), Box<dyn Error>> {
    const USAGE: &str = "usage: dotenv-limbo-rust <astral-dotenv|dotenv|dotenvy>";
    let args: Vec<_> = env::args().skip(1).collect();
    let [harness] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let parse: Parser = match harness.as_str() {
        "astral-dotenv" => |case, input| Ok(parse_astral(case, input)),
        "dotenv" => parse_dotenv,
        "dotenvy" => |case, input| {
            let result = dotenvy::from_read_iter(input).collect();
            Ok(observation(&case.id, result))
        },
        _ => return Err(USAGE.into()),
    };

    let suite: Suite = serde_json::from_reader(io::stdin().lock())?;
    if suite.version != 1 {
        return Err(format!("unsupported suite version {}", suite.version).into());
    }

    let mut results = Vec::new();
    for case in suite.testcases {
        let input = STANDARD.decode(&case.input_base64)?;
        results.push(parse(&case, &input)?);
    }

    let report = json!({"version": 1, "harness": harness, "results": results});
    serde_json::to_writer(io::stdout().lock(), &report)?;
    Ok(())
}
