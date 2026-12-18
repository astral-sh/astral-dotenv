//! Check the default resource limits with small inputs that expand repeatedly.

use astral_dotenv::{Env, ParseErrorKind, parse};
use test_case::test_case;

#[test_case("A=$A!", ParseErrorKind::ValueTooLong; "one MiB per value")]
#[test_case("A=$A\n".repeat(6) + "A=x\nB=!", ParseErrorKind::TotalTooLong; "eight MiB in total")]
fn default_limits(suffix: impl AsRef<str>, kind: ParseErrorKind) {
    // Doubling from one byte gives a final value of 1 MiB and a running
    // total one byte short of 2 MiB. Only the final '!' exceeds the limit.
    let mut input = String::from("A=x\n");
    input.push_str(&"A=$A$A\n".repeat(20));
    input.push_str(suffix.as_ref());

    let error = parse(&input, &Env::default(), Default::default()).unwrap_err();
    assert_eq!(error.kind(), kind);
    assert_eq!(error.span(), input.len() - 1..input.len());
}
