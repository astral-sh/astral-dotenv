use std::fmt;
use std::ops::Range;

use memchr::{memchr_iter, memrchr};

/// The reason [`parse`](crate::parse) failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum ParseErrorKind {
    /// The source contains an invalid or incomplete UTF-8 sequence.
    InvalidUtf8,
    /// A forbidden control character or a lone carriage return occurred.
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
    /// The referenced variable has no preceding assignment in effect.
    UndefinedVariable,
    /// A value exceeded [`max_value_bytes`](crate::ParseOptions::max_value_bytes).
    ValueTooLong,
    /// The file exceeded [`max_total_bytes`](crate::ParseOptions::max_total_bytes).
    TotalTooLong,
}

/// A parse failure and its location in the original input.
///
/// The error retains no source text or expanded values.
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

    /// Returns the half-open byte range in the original input, including any BOM in the offsets.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Returns the one-based line at the start of the span.
    #[must_use]
    pub fn line(&self) -> usize {
        self.line
    }

    /// Returns the one-based column in Unicode scalar values, excluding the initial BOM.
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
