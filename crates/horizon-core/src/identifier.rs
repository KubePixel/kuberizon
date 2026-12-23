//! Validated resource identifiers, with Java hashing and path-first ordering.
use crate::java_hash_map::JavaKey;
use std::{cmp::Ordering, fmt, sync::Arc};
#[derive(Debug, PartialEq, Eq)]
struct Data {
    namespace: Box<str>,
    path: Box<str>,
    hash: i32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identifier(Arc<Data>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentifierError {
    Namespace,
    Path,
}
impl fmt::Display for IdentifierError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Namespace => "invalid identifier namespace",
            Self::Path => "invalid identifier path",
        })
    }
}
impl std::error::Error for IdentifierError {}
fn valid(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || b"_.-".contains(&c)
}
fn hash(s: &str) -> i32 {
    s.bytes()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}
impl Identifier {
    pub fn from_parts(namespace: &str, path: &str) -> Result<Self, IdentifierError> {
        if namespace == ".." || !namespace.bytes().all(valid) {
            return Err(IdentifierError::Namespace);
        }
        if !path.bytes().all(|c| valid(c) || c == b'/') {
            return Err(IdentifierError::Path);
        }
        Ok(Self(Arc::new(Data {
            namespace: namespace.into(),
            path: path.into(),
            hash: hash(namespace).wrapping_mul(31).wrapping_add(hash(path)),
        })))
    }
    /// A fully qualified identifier with nonempty namespace and path.
    pub fn parse_namespaced(text: &str) -> Option<Self> {
        let (namespace, path) = text.split_once(':')?;
        if namespace.is_empty() || path.is_empty() {
            return None;
        }
        Self::from_parts(namespace, path).ok()
    }
    pub fn parse(text: &str) -> Result<Self, IdentifierError> {
        let (namespace, path) = text.split_once(':').unwrap_or(("minecraft", text));
        Self::from_parts(
            if namespace.is_empty() {
                "minecraft"
            } else {
                namespace
            },
            path,
        )
    }
    pub fn namespace(&self) -> &str {
        &self.0.namespace
    }
    pub fn path(&self) -> &str {
        &self.0.path
    }
    pub fn hash_code(&self) -> i32 {
        self.0.hash
    }
}
/// `Identifier.parse` on an id read from a file: one written without a
/// namespace, or with an empty one, is `minecraft`'s. Text that is not an
/// identifier is returned as written.
pub fn parse_or_keep(text: &str) -> String {
    Identifier::parse(text).map_or_else(|_| text.to_owned(), |id| id.to_string())
}
/// The order a data pack registry holds its entries in, for ids written `ns:path`:
/// `ResourceManagerRegistryLoadTask` registers them sorted by their files'
/// `Identifier` (`<folder>/<path>.json`), whose `compareTo` compares the path
/// first and the namespace second. The `.json` counts: `x-y` comes before `x`.
/// Whatever numbers or picks a registry's entries at random goes by it.
pub fn registry_order(a: &str, b: &str) -> Ordering {
    fn split(id: &str) -> (&str, &str) {
        id.split_once(':').unwrap_or(("minecraft", id))
    }
    fn file(path: &str) -> impl Iterator<Item = u8> {
        path.bytes().chain(*b".json")
    }
    let ((a_space, a_path), (b_space, b_path)) = (split(a), split(b));
    file(a_path)
        .cmp(file(b_path))
        .then_with(|| a_space.cmp(b_space))
}
impl Ord for Identifier {
    fn cmp(&self, other: &Self) -> Ordering {
        self.path()
            .cmp(other.path())
            .then_with(|| self.namespace().cmp(other.namespace()))
    }
}
impl PartialOrd for Identifier {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl fmt::Display for Identifier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.namespace(), self.path())
    }
}
impl JavaKey for Identifier {
    fn java_hash(&self) -> i32 {
        self.hash_code()
    }
    fn comparable_compare(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
    fn tie_break(&self, other: &Self) -> std::cmp::Ordering {
        self.cmp(other)
    }
}

impl From<&Identifier> for String {
    fn from(id: &Identifier) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for Identifier {
    type Error = IdentifierError;
    fn try_from(text: String) -> Result<Self, IdentifierError> {
        Self::parse(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registry_is_ordered_by_file_path_then_namespace() {
        let mut ids = [
            "minecraft:b",
            "b:same",
            "minecraft:a",
            "a:same",
            "z:a_b",
            "z:a",
            "m:a/b",
            "m:a-b",
        ];
        ids.sort_by(|a, b| registry_order(a, b));
        // `-` sorts before the `.` of `.json`, `/` and `_` after it.
        assert_eq!(
            ids,
            [
                "m:a-b",
                "minecraft:a",
                "z:a",
                "m:a/b",
                "z:a_b",
                "minecraft:b",
                "a:same",
                "b:same",
            ]
        );
    }

    /// `Identifier.isValidNamespace` rejects the namespace `..` and nothing else that has valid
    /// characters: `.`, `...` and `a.b` stay valid, and `..` stays valid as a path.
    #[test]
    fn only_the_namespace_dot_dot_is_refused() {
        assert_eq!(
            Identifier::from_parts("..", "x"),
            Err(IdentifierError::Namespace)
        );
        assert_eq!(Identifier::parse("..:x"), Err(IdentifierError::Namespace));
        assert_eq!(Identifier::parse_namespaced("..:x"), None);
        for namespace in [".", "...", "a.b", "..a", "a..", "minecraft"] {
            let id = Identifier::from_parts(namespace, "x").expect(namespace);
            assert_eq!(id.to_string(), format!("{namespace}:x"));
        }
        assert_eq!(
            Identifier::from_parts("a", "..").map(|id| id.to_string()),
            Ok("a:..".to_owned())
        );
    }

    /// A character outside `[a-z0-9_.-]` is refused in the namespace; `/` only in the path.
    #[test]
    fn invalid_characters_are_still_refused() {
        assert_eq!(
            Identifier::from_parts("A", "x"),
            Err(IdentifierError::Namespace)
        );
        assert_eq!(
            Identifier::from_parts("a/b", "x"),
            Err(IdentifierError::Namespace)
        );
        assert_eq!(
            Identifier::from_parts("a", "x y"),
            Err(IdentifierError::Path)
        );
        assert!(Identifier::from_parts("a", "x/y").is_ok());
    }
}
