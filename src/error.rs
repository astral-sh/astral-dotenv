use std::fmt;
use std::ops::Range;

use memchr::{memchr_iter, memrchr};

/// A failure to read the process environment with [`Env::from_std`](crate::Env::from_std).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum FromStdError {
    /// A variable name isn't valid Unicode.
    NonUnicodeName,
    /// A variable value isn't valid Unicode.
    NonUnicodeValue,
}

impl fmt::Display for FromStdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NonUnicodeName => "environment variable name is not valid Unicode",
            Self::NonUnicodeValue => "environment variable value is not valid Unicode",
        })
    }
}

impl std::error::Error for FromStdError {}

/// The reason [`parse`](crate::parse) failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ParseErrorKind {
    /// The source contains an invalid or incomplete UTF-8 sequence.
    InvalidUtf8,
    /// The input contains a disallowed ASCII control character, e.g. a lone CR.
    InvalidControl,
    /// A definition did not start with a valid variable name.
    ExpectedVariable,
    /// Unexpected text followed a definition.
    ExpectedEndOfRecord,
    /// A quoted value has no closing quote.
    UnterminatedQuote,
    /// An escape is incomplete or unsupported in this quote style.
    InvalidEscape,
    /// A dollar sign did not start a complete reference.
    InvalidReference,
    /// The referenced variable is missing or [unassigned](crate::Value::Unassigned).
    UndefinedVariable,
    /// A value exceeded [`max_value_bytes`](crate::ParseOptions::max_value_bytes).
    ValueTooLong,
    /// The combined size of the expanded values exceeded
    /// [`max_total_bytes`](crate::ParseOptions::max_total_bytes).
    TotalTooLong,
}

/// A parse failure and its location in the original input.
///
/// The error retains no source text or expanded values.
///
/// ```
/// use astral_dotenv::{Env, ParseErrorKind, parse};
///
/// let data = "A=ok\nB=é$MISSING";
/// let error = parse(data, &Env::default(), Default::default()).unwrap_err();
///
/// assert_eq!(error.kind(), ParseErrorKind::UndefinedVariable);
/// assert_eq!(&data[error.span()], "$MISSING");
/// assert_eq!((error.line(), error.column()), (2, 4));
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseError {
    kind: ParseErrorKind,
    span: Range<usize>,
    line: usize,
    column: usize,
}

impl ParseError {
    pub(crate) fn new(kind: ParseErrorKind, source: &str, span: Range<usize>) -> Self {
        // Compute positions only on failure. An initial BOM occupies bytes
        // in the source but does not contribute to the first column.
        let prefix = &source[..span.start];
        let prefix = prefix.strip_prefix('\u{feff}').unwrap_or(prefix);
        let line = memchr_iter(b'\n', prefix.as_bytes()).count() + 1;
        let line_start = memrchr(b'\n', prefix.as_bytes()).map_or(0, |i| i + 1);
        let column = prefix[line_start..].chars().count() + 1;

        Self {
            kind,
            span,
            line,
            column,
        }
    }

    /// Returns the cause of the error.
    #[must_use]
    pub fn kind(&self) -> ParseErrorKind {
        self.kind
    }

    /// Returns the zero-based byte range of the error in the original input.
    /// Offsets include any leading UTF-8 BOM.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Returns the one-based line number at the start of the [span](Self::span).
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the one-based column at the start of the [span](Self::span).
    /// Columns count Unicode scalar values, excluding any leading UTF-8 BOM.
    #[must_use]
    pub fn column(&self) -> usize {
        self.column
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self.kind {
            ParseErrorKind::InvalidUtf8 => "invalid UTF-8",
            ParseErrorKind::InvalidControl => "invalid control character",
            ParseErrorKind::ExpectedVariable => "expected a variable name",
            ParseErrorKind::ExpectedEndOfRecord => "expected the end of a definition",
            ParseErrorKind::UnterminatedQuote => "unterminated quoted value",
            ParseErrorKind::InvalidEscape => "invalid escape sequence",
            ParseErrorKind::InvalidReference => "invalid variable reference",
            ParseErrorKind::UndefinedVariable => "reference to an undefined variable",
            ParseErrorKind::ValueTooLong => "expanded value exceeds its byte limit",
            ParseErrorKind::TotalTooLong => "expanded values exceed the total byte limit",
        };
        write!(
            f,
            "{message} at line {}, column {}",
            self.line(),
            self.column()
        )
    }
}

impl std::error::Error for ParseError {}
