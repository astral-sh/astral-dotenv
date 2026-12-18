use std::ffi::OsString;

use indexmap::{IndexMap, map};

use crate::FromStdError;

/// A variable's value in an [`Env`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Value {
    /// A definition without an assignment, e.g. `FOO`.
    Unassigned,
    /// The expanded value, including the empty string for `FOO=`.
    Assigned(String),
}

impl Value {
    /// Returns the expanded text, or `None` for [`Value::Unassigned`].
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Unassigned => None,
            Self::Assigned(value) => Some(value),
        }
    }
}

/// A mapping of case-sensitive variable names to [`Value`]s.
///
/// [`parse`](crate::parse) returns the final definition of each name in the file.
///
/// ```
/// use astral_dotenv::{Env, Value, parse};
///
/// let env = parse("FOO\nBAR=", &Env::default(), Default::default())?;
///
/// assert_eq!(env.get("FOO"), Some(&Value::Unassigned));
/// assert_eq!(env.get("BAR").and_then(Value::as_str), Some(""));
/// assert_eq!(env.get("MISSING"), None);
/// # Ok::<(), astral_dotenv::ParseError>(())
/// ```
#[derive(Clone, Debug, Default)]
pub struct Env {
    entries: IndexMap<String, Value>,
}

impl Env {
    /// Takes a snapshot of the current process's environment.
    ///
    /// This includes names that can't be referenced in a dotenv file.
    ///
    /// # Errors
    ///
    /// Returns a [`FromStdError`] if any name or value isn't valid Unicode.
    pub fn from_std() -> Result<Self, FromStdError> {
        Self::from_vars(std::env::vars_os())
    }

    fn from_vars(
        vars: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Result<Self, FromStdError> {
        vars.into_iter()
            .map(|(name, value)| {
                let name = name
                    .into_string()
                    .map_err(|_| FromStdError::NonUnicodeName)?;
                let value = value
                    .into_string()
                    .map_err(|_| FromStdError::NonUnicodeValue)?;
                Ok((name, Value::Assigned(value)))
            })
            .collect()
    }

    /// Returns the number of distinct names, including unassigned variables.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the environment contains no definitions.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the [`Value`] for `name`, or `None` if `name` is absent.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.entries.get(name)
    }

    /// Iterates over `(name, value)` pairs.
    pub fn iter(&self) -> Iter<'_> {
        Iter(self.entries.iter())
    }

    pub(crate) fn insert(&mut self, name: &str, value: Value) {
        if let Some(current) = self.entries.get_mut(name) {
            *current = value;
        } else {
            self.entries.insert(name.to_owned(), value);
        }
    }
}

/// Collects definitions into an [`Env`]. The last definition of each name wins.
///
/// ```
/// use astral_dotenv::{Env, Value, parse};
///
/// let ambient = Env::from_iter([("HOME".to_owned(), Value::Assigned("/tmp".to_owned()))]);
/// let env = parse("CACHE=$HOME/cache", &ambient, Default::default())?;
///
/// assert_eq!(env.get("CACHE").and_then(Value::as_str), Some("/tmp/cache"));
/// assert_eq!(env.get("HOME"), None);
/// # Ok::<(), astral_dotenv::ParseError>(())
/// ```
impl FromIterator<(String, Value)> for Env {
    fn from_iter<T: IntoIterator<Item = (String, Value)>>(iter: T) -> Self {
        Self {
            entries: iter.into_iter().collect(),
        }
    }
}

/// The borrowing iterator returned by [`Env::iter`].
#[derive(Clone, Debug)]
pub struct Iter<'a>(map::Iter<'a, String, Value>);

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a str, &'a Value);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next().map(|(name, value)| (name.as_str(), value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for Iter<'_> {}

impl<'a> IntoIterator for &'a Env {
    type Item = (&'a str, &'a Value);
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// The consuming iterator returned by [`Env::into_iter`].
#[derive(Debug)]
pub struct IntoIter(map::IntoIter<String, Value>);

impl Iterator for IntoIter {
    type Item = (String, Value);

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl ExactSizeIterator for IntoIter {}

impl IntoIterator for Env {
    type Item = (String, Value);
    type IntoIter = IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        IntoIter(self.entries.into_iter())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::ffi::OsString;

    use insta::assert_compact_debug_snapshot;
    #[cfg(any(unix, windows))]
    use test_case::test_case;

    use super::{Env, Value};
    #[cfg(any(unix, windows))]
    use crate::FromStdError;
    use crate::parse;

    #[test]
    fn from_std_captures_the_process_environment() {
        let vars: Vec<_> = std::env::vars_os().collect();
        let expected: Option<HashMap<_, _>> = vars
            .iter()
            .map(|(name, value)| name.to_str().zip(value.to_str()))
            .collect();
        let snapshot = Env::from_std();
        let actual = snapshot.as_ref().ok().map(|env| {
            env.iter()
                .map(|(name, value)| (name, value.as_str().unwrap()))
                .collect::<HashMap<_, _>>()
        });

        // Don't print environment values on failure.
        assert!(actual == expected);
    }

    #[test]
    fn process_variables_are_kept_verbatim() {
        let env = Env::from_vars([
            ("ProgramFiles(x86)".into(), "$HOME\\bin".into()),
            ("CAFÉ".into(), OsString::new()),
        ])
        .unwrap();

        assert_eq!(
            env.get("ProgramFiles(x86)").and_then(Value::as_str),
            Some("$HOME\\bin")
        );
        assert_eq!(env.get("CAFÉ").and_then(Value::as_str), Some(""));
    }

    #[cfg(unix)]
    fn non_unicode() -> OsString {
        use std::os::unix::ffi::OsStringExt;

        OsString::from_vec(vec![0xff])
    }

    #[cfg(windows)]
    fn non_unicode() -> OsString {
        use std::os::windows::ffi::OsStringExt;

        OsString::from_wide(&[0xd800])
    }

    #[cfg(any(unix, windows))]
    #[test_case(non_unicode(), "secret".into(), FromStdError::NonUnicodeName
        => "environment variable name is not valid Unicode"; "name")]
    #[test_case("TOKEN".into(), non_unicode(), FromStdError::NonUnicodeValue
        => "environment variable value is not valid Unicode"; "value")]
    fn non_unicode_process_variable(
        name: OsString,
        value: OsString,
        expected: FromStdError,
    ) -> String {
        let error = Env::from_vars([("VALID".into(), "ok".into()), (name, value)]).unwrap_err();
        assert_eq!(error, expected);
        error.to_string()
    }

    #[test]
    fn collecting_keeps_the_last_definition() {
        let env = Env::from_iter([
            ("A".to_owned(), Value::Assigned("first".to_owned())),
            ("A".to_owned(), Value::Unassigned),
        ]);
        assert_eq!(env.get("A"), Some(&Value::Unassigned));
    }

    #[test]
    fn unassigned_names_count_as_definitions() {
        let env = parse("FOO", &Env::default(), Default::default()).unwrap();
        assert!(!env.is_empty());
        assert_eq!(env.get("FOO").map(Value::as_str), Some(None));
        assert_eq!(env.get("foo"), None);
    }

    #[test]
    fn iteration_yields_each_final_definition_once() {
        let env = parse("Z=one\nA\nZ=two\nB=", &Env::default(), Default::default()).unwrap();
        let mut borrowed: Vec<_> = (&env)
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.clone()))
            .collect();
        let mut owned: Vec<_> = env.into_iter().collect();

        borrowed.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        owned.sort_unstable_by(|a, b| a.0.cmp(&b.0));

        assert_compact_debug_snapshot!(
            borrowed,
            @r#"[("A", Unassigned), ("B", Assigned("")), ("Z", Assigned("two"))]"#
        );
        assert_eq!(owned, borrowed);
    }
}
