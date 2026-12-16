//! Resource identifiers (`Identifier`).

#[inline]
fn is_ns_byte(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
}

#[inline]
fn is_path_byte(b: u8) -> bool {
    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-' | b'/')
}

#[inline]
fn with_default_namespace(path: &str) -> String {
    const PREFIX: &str = "minecraft:";
    let mut out = String::with_capacity(PREFIX.len() + path.len());
    out.push_str(PREFIX);
    out.push_str(path);
    out
}

/// `Util.makeDescriptionId(kind, id)`: `<kind>.<namespace>.<path>` with every `/` of the path
/// as `.` (`block.visualworkbench.minecraft.crafting_table` for
/// `visualworkbench:minecraft/crafting_table`); an id without a namespace is `minecraft`'s.
pub fn description_id(kind: &str, id: &str) -> String {
    let (namespace, path) = id.split_once(':').unwrap_or(("minecraft", id));
    format!("{kind}.{namespace}.{}", path.replace('/', "."))
}

/// Identifier.parse: `ns:path` or `path`, validated.
pub fn parse_identifier(raw: &str) -> Option<String> {
    match raw.split_once(':') {
        Some((ns, path)) if !ns.is_empty() => {
            if ns != ".." && ns.bytes().all(is_ns_byte) && path.bytes().all(is_path_byte) {
                Some(raw.to_owned())
            } else {
                None
            }
        }
        Some(("", path)) => path
            .bytes()
            .all(is_path_byte)
            .then(|| with_default_namespace(path)),
        None => raw
            .bytes()
            .all(is_path_byte)
            .then(|| with_default_namespace(raw)),
        Some(_) => unreachable!(),
    }
}

/// `Identifier.CODEC` parsing an entity id: lowercase namespace and path
/// characters, `minecraft` when the namespace is left out.
pub fn normalize_id(s: &str) -> Option<String> {
    match s.split_once(':') {
        Some((ns, path)) if !ns.is_empty() => {
            if ns.bytes().all(is_ns_byte) && path.bytes().all(is_path_byte) {
                Some(s.to_owned())
            } else {
                None
            }
        }
        Some(("", path)) => path
            .bytes()
            .all(is_path_byte)
            .then(|| with_default_namespace(path)),
        None => s
            .bytes()
            .all(is_path_byte)
            .then(|| with_default_namespace(s)),
        Some(_) => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    /// `Util.makeDescriptionId`: every `/` of the path becomes `.`.
    #[test]
    fn a_description_id_writes_each_path_separator_as_a_dot() {
        assert_eq!(
            super::description_id("block", "visualworkbench:minecraft/crafting_table"),
            "block.visualworkbench.minecraft.crafting_table"
        );
        assert_eq!(
            super::description_id("item", "stick"),
            "item.minecraft.stick"
        );
    }
}
