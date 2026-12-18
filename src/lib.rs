//! Parse dotenv (`.env`) files.
//!
//! [`parse`] reads definitions in file order. In bare and double-quoted values,
//! `$NAME` and `${NAME}` refer to the most recent definition of `NAME` in the file.
//! If the file hasn't yet defined `NAME`, [`parse`] looks it up in the ambient
//! [`Env`]. In single quotes, `$` is literal.
//!
//! Here, the last line leaves `HOST` unassigned without changing `URL`.
//!
//! ```
//! use astral_dotenv::{Env, Value, parse};
//!
//! let data = "HOST=localhost\nURL=https://$HOST\nHOST\n";
//! let env = parse(data, &Env::default(), Default::default())?;
//!
//! assert_eq!(env.get("URL").and_then(Value::as_str), Some("https://localhost"));
//! assert_eq!(env.get("HOST"), Some(&Value::Unassigned));
//! # Ok::<(), astral_dotenv::ParseError>(())
//! ```
//!
//! # Passing assignments to a child process
//!
//! [`Env::from_std`] makes the parent's environment available for expansion.
//! This example skips unassigned variables, so the child can inherit them
//! from the parent.
//!
//! ```no_run
//! use std::process::Command;
//!
//! use astral_dotenv::{Env, Value, parse};
//!
//! let ambient = Env::from_std()?;
//! let env = parse(std::fs::read(".env")?, &ambient, Default::default())?;
//! let mut command = Command::new("my-app");
//!
//! for (name, value) in &env {
//!     if let Value::Assigned(text) = value {
//!         command.env(name, text);
//!     }
//! }
//!
//! command.status()?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod env;
mod error;
mod parser;

pub use env::{Env, IntoIter, Iter, Value};
pub use error::{FromStdError, ParseError, ParseErrorKind};

/// How [`parse`] handles missing or [unassigned](Value::Unassigned) variables
/// when a reference has no fallback.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UndefinedVariables {
    /// Reject the reference with [`ParseErrorKind::UndefinedVariable`].
    #[default]
    Error,
    /// Expand the reference to the empty string.
    Empty,
}

/// Extensions and resource limits for [`parse`].
///
/// ```
/// use astral_dotenv::{Env, ParseOptions, UndefinedVariables, Value, parse};
///
/// let options = ParseOptions {
///     fallbacks: true,
///     lax_assignment: true,
///     undefined_variables: UndefinedVariables::Empty,
///     ..Default::default()
/// };
///
/// let input = "URL = https://${HOST:-example.com}/$PATH_SUFFIX";
/// let env = parse(input, &Env::default(), options)?;
/// assert_eq!(env.get("URL").and_then(Value::as_str), Some("https://example.com/"));
/// # Ok::<(), astral_dotenv::ParseError>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseOptions {
    /// Allow spaces and tabs on either side of `=`. Defaults to `false`.
    pub lax_assignment: bool,
    /// Allow `${NAME-word}` for undefined variables and `${NAME:-word}` for
    /// undefined or empty variables. Defaults to `false`.
    pub fallbacks: bool,
    /// How to handle references to undefined variables.
    /// Defaults to [`UndefinedVariables::Error`].
    pub undefined_variables: UndefinedVariables,
    /// Maximum size of one value in bytes after escape processing and
    /// variable expansion. Defaults to 1 MiB.
    pub max_value_bytes: usize,
    /// Maximum total size of all expanded values in bytes, including
    /// those replaced by later definitions. Defaults to 8 MiB.
    pub max_total_bytes: usize,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            lax_assignment: false,
            fallbacks: false,
            undefined_variables: UndefinedVariables::Error,
            max_value_bytes: 1024 * 1024,
            max_total_bytes: 8 * 1024 * 1024,
        }
    }
}

/// Parses a UTF-8 dotenv file into an owned [`Env`].
///
/// Only names defined in `input` appear in the result. Pass [`Env::default()`]
/// for an empty ambient environment or [`Env::from_std()`] to expand references
/// against the current process's environment.
///
/// # Errors
///
/// Returns a [`ParseError`] for invalid UTF-8, syntax errors, or values that
/// exceed the limits in [`ParseOptions`]. By default, references to
/// [undefined variables](UndefinedVariables) are also errors.
pub fn parse(
    input: impl AsRef<[u8]>,
    ambient: &Env,
    options: ParseOptions,
) -> Result<Env, ParseError> {
    parser::parse(input.as_ref(), ambient, options)
}
