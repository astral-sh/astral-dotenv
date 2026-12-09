use indexmap::{IndexMap, map};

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

/// The final definitions returned by [`parse`](crate::parse).
///
/// Variable names are case-sensitive.
///
/// ```
/// use astral_dotenv::{Value, parse};
///
/// let env = parse("FOO\nBAR=", Default::default())?;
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
    /// Returns the number of distinct names, including unassigned variables.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the file contains no definitions.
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
    use insta::assert_compact_debug_snapshot;

    use super::Value;
    use crate::parse;

    #[test]
    fn unassigned_names_count_as_definitions() {
        let env = parse("FOO", Default::default()).unwrap();
        assert!(!env.is_empty());
        assert_eq!(env.get("FOO").map(Value::as_str), Some(None));
        assert_eq!(env.get("foo"), None);
    }

    #[test]
    fn iteration_yields_each_final_definition_once() {
        let env = parse("Z=one\nA\nZ=two\nB=", Default::default()).unwrap();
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
