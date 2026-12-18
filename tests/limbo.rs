//! Run the dotenv-limbo corpus against the public parser API.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::Path;

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use astral_dotenv::{Env, ParseOptions, UndefinedVariables, Value, parse};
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
    #[serde(default)]
    ambient: BTreeMap<String, CaseValue>,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Extension {
    Fallbacks,
    LaxAssignment,
    UndefinedVariables,
}

#[derive(Deserialize)]
enum Expected {
    #[serde(rename = "FAILURE")]
    Failure,
    #[serde(untagged)]
    Definitions(BTreeMap<String, CaseValue>),
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum CaseValue {
    Assigned(String),
    Unassigned { unassigned: bool },
}

impl CaseValue {
    fn into_value(self) -> Result<Value, &'static str> {
        match self {
            Self::Assigned(value) => Ok(Value::Assigned(value)),
            Self::Unassigned { unassigned: true } => Ok(Value::Unassigned),
            Self::Unassigned { unassigned: false } => Err("the unassigned marker must be true"),
        }
    }
}

type LoadedCase = (Vec<u8>, Env, ParseOptions, Expected);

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
            Extension::Fallbacks => options.fallbacks = true,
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

    let ambient = case
        .ambient
        .into_iter()
        .map(|(name, value)| value.into_value().map(|value| (name, value)))
        .collect::<Result<Env, _>>()?;

    let input = if case.base64 {
        STANDARD.decode(body.strip_suffix('\n').unwrap_or(body))?
    } else {
        body.as_bytes().to_vec()
    };
    Ok((input, ambient, options, case.expected))
}

fn run_case(path: &Path, group: char) -> Result<(), Box<dyn Error>> {
    let (input, ambient, options, expected) = load_case(path, group)?;
    let result = parse(input, &ambient, options);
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
                let expected = value.into_value()?;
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
    let group = file.chars().next().unwrap();
    let (input, ambient, options, _) = load_case(&path, group).unwrap();
    let error = parse(&input, &ambient, options).unwrap_err();
    let span = error.span();
    let Ok(source) = str::from_utf8(&input) else {
        // Lossy decoding would change the byte offsets.
        let bytes = &input[span.clone()];
        return format!("{:?} {span:?} {bytes:02x?} — {error}", error.kind());
    };

    let snippet = Snippet::source(source).fold(false).annotation(
        AnnotationKind::Primary
            .span(span.clone())
            .label(format!("bytes {span:?}")),
    );
    let report = Level::ERROR
        .primary_title(error.to_string())
        .id(format!("{:?}", error.kind()))
        .element(snippet);
    Renderer::plain().term_width(120).render(&[report])
}

#[test]
fn source_locations() {
    assert_snapshot!(
        diagnostic("S053-truncated-utf8.txt"),
        @"InvalidUtf8 7..9 [e2, 82] — invalid UTF-8 at line 1, column 4"
    );

    assert_snapshot!(diagnostic("S054-multiline-escape.txt"), @r#"
    error[InvalidEscape]: invalid escape sequence at line 2, column 2
      |
    1 | A="one
    2 | é\q"
      |  ^^ bytes 10..12
    "#);

    assert_snapshot!(diagnostic("S039-lone-cr.txt"), @"
    error[InvalidControl]: invalid control character at line 1, column 5
      |
    1 | A=ok␍B=no
      |     ^ bytes 4..5
    ");

    assert_snapshot!(diagnostic("S015-leading-digit.txt"), @"
    error[ExpectedVariable]: expected a variable name at line 1, column 1
      |
    1 | 9NAME=value
      | ^ bytes 0..1
    ");

    assert_snapshot!(diagnostic("S016-non-ascii-name.txt"), @"
    error[ExpectedEndOfRecord]: expected the end of a definition at line 1, column 4
      |
    1 | CAFÉ=au-lait
      |    ^ bytes 3..5
    ");

    assert_snapshot!(diagnostic("S061-export-assignment-space.txt"), @"
    error[ExpectedEndOfRecord]: expected the end of a definition at line 1, column 13
      |
    1 | export NAME =value
      |             ^ bytes 12..13
    ");

    assert_snapshot!(diagnostic("S023-open-double-quote.txt"), @r#"
    error[UnterminatedQuote]: unterminated quoted value at line 2, column 3
      |
    1 |   A=ok
    2 |   B="unfinished
      |  ___^
    3 | | still open
      | |__________^ bytes 7..29
    "#);
}

#[test]
fn literal_limit_locations() {
    assert_snapshot!(diagnostic("S043-value-limit.txt"), @"
    error[ValueTooLong]: expanded value exceeds its byte limit at line 1, column 4
      |
    1 | A=éé
      |    ^ bytes 4..6
    ");

    assert_snapshot!(diagnostic("S055-multiline-total-limit.txt"), @r#"
    error[TotalTooLong]: expanded values exceed the total byte limit at line 2, column 1
      |
    1 | A="ab
    2 | 量y"
      | ^^ bytes 6..9
    "#);
}

#[test]
fn expansion_diagnostics() {
    assert_snapshot!(diagnostic("S032-open-reference.txt"), @"
    error[InvalidReference]: invalid variable reference at line 2, column 3
      |
    1 | A=1
    2 | B=${A
      |   ^^^ bytes 6..9
    ");

    assert_snapshot!(diagnostic("S033-forward-reference.txt"), @"
    error[UndefinedVariable]: reference to an undefined variable at line 2, column 3
      |
    1 | A=ok
    2 | B=${C}
      |   ^^^^ bytes 7..11
    3 | C=later
      |
    ");

    assert_snapshot!(diagnostic("S044-expansion-limit.txt"), @"
    error[ValueTooLong]: expanded value exceeds its byte limit at line 2, column 5
      |
    1 | A=ab
    2 | B=$A$A
      |     ^^ bytes 9..11
    ");

    assert_snapshot!(diagnostic("S045-total-limit.txt"), @"
    error[TotalTooLong]: expanded values exceed the total byte limit at line 3, column 3
      |
    1 | A=ab
    2 | A=c
    3 | B=$A
      |   ^^ bytes 11..13
    ");

    assert_snapshot!(diagnostic("S067-ambient-masked.txt"), @"
    error[UndefinedVariable]: reference to an undefined variable at line 2, column 3
      |
    1 | A
    2 | B=$A
      |   ^^ bytes 4..6
    ");

    assert_snapshot!(diagnostic("S070-ambient-value-limit.txt"), @"
    error[ValueTooLong]: expanded value exceeds its byte limit at line 1, column 5
      |
    1 | B=$A${A}
      |     ^^^^ bytes 4..8
    ");

    assert_snapshot!(diagnostic("X025-incomplete-fallback.txt"), @r#"
    error[InvalidReference]: invalid variable reference at line 1, column 4
      |
    1 | A="${B:-value"
      |    ^^^^^^^^^^ bytes 3..13
    "#);

    assert_snapshot!(diagnostic("X028-fallback-overflow.txt"), @"
    error[ValueTooLong]: expanded value exceeds its byte limit at line 1, column 9
      |
    1 | A=x${B:-é}
      |         ^ bytes 8..10
    ");
}
