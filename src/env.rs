use indexmap::{IndexMap, map};

/// The final definition of a variable in an [`Env`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Value {
    /// The variable was defined without an assignment, as in `FOO`.
    Unassigned,
    /// The fully expanded value, which is empty for `FOO=`.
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
/// Iteration visits each name once, in order of first appearance.
/// Redefining a name replaces its value without moving it.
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

    /// Looks up a case-sensitive name. Only an absent name returns `None`.
    ///
    /// ```
    /// use astral_dotenv::{parse, Value};
    ///
    /// let env = parse("FOO\nBAR=", Default::default())?;
    /// assert_eq!(env.get("FOO"), Some(&Value::Unassigned));
    /// assert_eq!(env.get("BAR").and_then(Value::as_str), Some(""));
    /// assert_eq!(env.get("foo"), None);
    /// # Ok::<(), astral_dotenv::ParseError>(())
    /// ```
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.entries.get(name)
    }

    /// Borrows the final definitions in order of first appearance.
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

/// Borrowed definitions from [`Env::iter`].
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

/// Owned definitions from [`Env::into_iter`].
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
    fn iteration_preserves_first_appearance() {
        let env = parse("Z=one\nA\nZ=two\nB=", Default::default()).unwrap();
        let borrowed: Vec<_> = (&env)
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value.clone()))
            .collect();

        assert_compact_debug_snapshot!(
            borrowed,
            @r#"[("Z", Assigned("two")), ("A", Unassigned), ("B", Assigned(""))]"#
        );
        assert_eq!(env.len(), borrowed.len());
        assert_eq!(env.into_iter().collect::<Vec<_>>(), borrowed);
    }
}
