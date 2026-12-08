//! Run the dotenv-limbo corpus against the public parser API.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use astral_dotenv::{ParseOptions, UndefinedVariables, Value, parse};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use insta::assert_snapshot;
use serde::Deserialize;
use test_case::test_case;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    description: String,
    #[serde(default)]
    base64: bool,
    #[serde(default)]
    extensions: Vec<Extension>,
    max_value_bytes: Option<usize>,
    max_total_bytes: Option<usize>,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Extension {
    LaxAssignment,
    UndefinedVariables,
}

#[derive(Deserialize)]
enum Expected {
    #[serde(rename = "FAILURE")]
    Failure,
    #[serde(untagged)]
    Definitions(BTreeMap<String, ExpectedValue>),
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum ExpectedValue {
    Assigned(String),
    Unassigned { unassigned: bool },
}

type LoadedCase = (Vec<u8>, ParseOptions, Expected);

fn load_case(path: &Path, group: char) -> Result<LoadedCase, Box<dyn Error>> {
    let source = fs::read_to_string(path)?;
    let (header, body) = source
        .strip_prefix("+++\n")
        .and_then(|s| s.split_once("\n+++\n\n"))
        .ok_or("expected +++ delimiters and one blank line before the body")?;
    let case: Case = toml::from_str(header)?;
    if case.description.trim().is_empty() {
        return Err("missing description".into());
    }
    if case.extensions.is_empty() != (group == 'S') {
        return Err("extensions must be specified for X cases only".into());
    }

    let mut options = ParseOptions::default();
    for extension in case.extensions {
        match extension {
            Extension::LaxAssignment => options.lax_assignment = true,
            Extension::UndefinedVariables => {
                options.undefined_variables = UndefinedVariables::Empty
            }
        }
    }
    if let Some(limit) = case.max_value_bytes {
        options.max_value_bytes = limit;
    }
    if let Some(limit) = case.max_total_bytes {
        options.max_total_bytes = limit;
    }

    let input = if case.base64 {
        STANDARD.decode(body.strip_suffix('\n').unwrap_or(body))?
    } else {
        body.as_bytes().to_vec()
    };
    Ok((input, options, case.expected))
}

fn run_case(path: &Path, group: char) -> Result<(), Box<dyn Error>> {
    let (input, options, expected) = load_case(path, group)?;
    let result = parse(input, options);
    match expected {
        Expected::Failure => {
            if result.is_ok() {
                return Err("expected a parse error".into());
            }
        }
        Expected::Definitions(definitions) => {
            let env = result?;
            assert_eq!(env.len(), definitions.len(), "{}", path.display());
            for (name, value) in definitions {
                let expected = match value {
                    ExpectedValue::Assigned(value) => Value::Assigned(value),
                    ExpectedValue::Unassigned { unassigned: true } => Value::Unassigned,
                    ExpectedValue::Unassigned { unassigned: false } => {
                        return Err("the unassigned marker must be true".into());
                    }
                };
                assert_eq!(
                    env.get(&name),
                    Some(&expected),
                    "{}: {name}",
                    path.display()
                );
            }
        }
    }
    Ok(())
}

#[test_case('S'; "standard")]
#[test_case('X'; "extensions")]
fn limbo(group: char) {
    let mut cases = BTreeMap::new();
    for entry in fs::read_dir("dotenv-limbo/cases").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "txt") {
            continue;
        }
        let stem = path.file_stem().unwrap().to_str().unwrap();
        let (id, slug) = stem
            .split_once('-')
            .expect("expected a testcase ID and slug");
        assert!(
            id.starts_with(['S', 'X'])
                && id.len() == 4
                && id[1..].bytes().all(|byte| byte.is_ascii_digit())
                && !slug.is_empty(),
            "invalid testcase name: {stem}"
        );
        if !id.starts_with(group) {
            continue;
        }
        if let Some(previous) = cases.insert(id.to_owned(), path) {
            panic!("duplicate testcase ID for {}", previous.display());
        }
    }

    assert!(!cases.is_empty(), "no {group} cases found");
    for path in cases.values() {
        run_case(path, group).unwrap_or_else(|err| panic!("{}: {err}", path.display()));
    }
}

fn diagnostic(file: &str) -> String {
    let path = Path::new("dotenv-limbo/cases").join(file);
    let (input, options, _) = load_case(&path, 'S').unwrap();
    let error = parse(input, options).unwrap_err();
    format!("{:?} {:?} — {error}", error.kind(), error.span())
}

#[test]
fn source_locations() {
    assert_snapshot!(
        diagnostic("S053-truncated-utf8.txt"),
        @"InvalidUtf8 7..9 — invalid UTF-8 at line 1, column 4"
    );
    assert_snapshot!(
        diagnostic("S054-multiline-escape.txt"),
        @"InvalidEscape 10..12 — invalid escape sequence at line 2, column 2"
    );
    assert_snapshot!(
        diagnostic("S039-lone-cr.txt"),
        @"InvalidControl 4..5 — invalid control character at line 1, column 5"
    );
    assert_snapshot!(
        diagnostic("S015-leading-digit.txt"),
        @"ExpectedVariable 0..1 — expected a variable name at line 1, column 1"
    );
    assert_snapshot!(
        diagnostic("S016-non-ascii-name.txt"),
        @"ExpectedEndOfRecord 3..5 — expected the end of a definition at line 1, column 4"
    );
    assert_snapshot!(
        diagnostic("S023-open-double-quote.txt"),
        @"UnterminatedQuote 7..29 — unterminated quoted value at line 2, column 3"
    );
}

#[test]
fn literal_limit_locations() {
    assert_snapshot!(
        diagnostic("S043-value-limit.txt"),
        @"ValueTooLong 4..6 — expanded value exceeds its byte limit at line 1, column 4"
    );
    assert_snapshot!(
        diagnostic("S055-multiline-total-limit.txt"),
        @"TotalTooLong 6..9 — expanded values exceed the total byte limit at line 2, column 1"
    );
}

#[test]
fn expansion_diagnostics() {
    assert_snapshot!(
        diagnostic("S032-open-reference.txt"),
        @"InvalidReference 6..9 — invalid variable reference at line 2, column 3"
    );
    assert_snapshot!(
        diagnostic("S033-forward-reference.txt"),
        @"UndefinedVariable 7..11 — reference to an undefined variable at line 2, column 3"
    );
    assert_snapshot!(
        diagnostic("S044-expansion-limit.txt"),
        @"ValueTooLong 9..11 — expanded value exceeds its byte limit at line 2, column 5"
    );
    assert_snapshot!(
        diagnostic("S045-total-limit.txt"),
        @"TotalTooLong 11..13 — expanded values exceed the total byte limit at line 3, column 3"
    );
}
