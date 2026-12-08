//! Parse dotenv files without reading or changing the process environment.
//!
//! [`parse`] returns an owned [`Env`] after the entire input has parsed.
//! Each reference expands using the most recent preceding definition.
//!
//! ```
//! use astral_dotenv::{Value, parse};
//!
//! let env = parse("HOST=localhost\nURL=https://$HOST\nTOKEN\n", Default::default())?;
//! assert_eq!(env.get("URL").and_then(Value::as_str), Some("https://localhost"));
//! assert_eq!(env.get("TOKEN"), Some(&Value::Unassigned));
//! # Ok::<(), astral_dotenv::ParseError>(())
//! ```
//!
//! To pass assignments to a child process, configure a [`Command`](std::process::Command).
//! This example leaves unassigned variables alone, so the child can inherit them.
//!
//! ```no_run
//! use std::process::Command;
//! use astral_dotenv::{Value, parse};
//!
//! let data = std::fs::read(".env")?;
//! let env = parse(data, Default::default())?;
//! let mut command = Command::new("my-app");
//! for (name, value) in &env {
//!     if let Value::Assigned(text) = value {
//!         command.env(name, text);
//!     }
//! }
//! let status = command.status()?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod env;
mod error;
mod parser;

pub use env::{Env, IntoIter, Iter, Value};
pub use error::{ParseError, ParseErrorKind};

/// How [`parse`] handles references to missing or unassigned variables.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UndefinedVariables {
    /// Reject the reference.
    #[default]
    Error,
    /// Expand the reference to the empty string.
    Empty,
}

/// Extensions and resource limits for [`parse`].
///
/// The default grammar requires assignments without spaces around `=` and
/// rejects references to undefined variables. Enable either extension as needed.
///
/// ```
/// use astral_dotenv::{ParseOptions, UndefinedVariables, Value, parse};
///
/// let options = ParseOptions {
///     lax_assignment: true,
///     undefined_variables: UndefinedVariables::Empty,
///     ..Default::default()
/// };
/// let env = parse("URL = https://example.com/$PATH_SUFFIX", options)?;
/// assert_eq!(env.get("URL").and_then(Value::as_str), Some("https://example.com/"));
/// # Ok::<(), astral_dotenv::ParseError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseOptions {
    /// Permit spaces and tabs on either side of `=`. A space or tab before
    /// `#` still introduces an inline comment.
    pub lax_assignment: bool,
    /// How to expand references to missing or unassigned names.
    pub undefined_variables: UndefinedVariables,
    /// Maximum UTF-8 bytes in one expanded value. Defaults to 1 MiB.
    pub max_value_bytes: usize,
    /// Maximum UTF-8 bytes across all expanded values, including those
    /// replaced by later definitions. Defaults to 8 MiB.
    pub max_total_bytes: usize,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            lax_assignment: false,
            undefined_variables: UndefinedVariables::Error,
            max_value_bytes: 1024 * 1024,
            max_total_bytes: 8 * 1024 * 1024,
        }
    }
}

/// Parses UTF-8 text or bytes into an [`Env`] using the supplied [`ParseOptions`].
///
/// Names and values are owned by the result. A later definition replaces an
/// earlier one, even when the later definition is [`Value::Unassigned`].
///
/// # Errors
///
/// Returns a [`ParseError`] for invalid UTF-8, malformed input, an unresolved
/// reference under the default policy, or an exceeded size limit. No partial
/// environment is returned.
pub fn parse(data: impl AsRef<[u8]>, options: ParseOptions) -> Result<Env, ParseError> {
    parser::parse(data.as_ref(), options)
}
