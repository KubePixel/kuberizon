//! NeoForge's `c:` convention tags, built in (item, block, fluid, entity type and worldgen biome): the tag ids `net.neoforged.neoforge.common.Tags`
//! names (`c:ingots/iron`, `c:storage_blocks/raw_gold`...) with the vanilla 26.3 members each one's
//! documented meaning gives (a parent tag includes its folder's tags). The data files are generated
//! from the public `Tags` field list and vanilla's registries and tags; a content mod's own
//! `data/c/tags` files merge over them as any tag layers do (`load_tag_lists`).
use std::{collections::BTreeMap, sync::OnceLock};

type Table = BTreeMap<String, Vec<String>>;

/// The built-in `c:` tags of a registry (`item`, `block`, `fluid`, `entity_type`): path
/// (`ingots/iron`) to its entries, ids and `#tags`. Empty for any other registry.
pub fn tags(registry: &str) -> &'static Table {
    static ALL: OnceLock<[Table; 5]> = OnceLock::new();
    static NONE: Table = Table::new();
    let all = ALL.get_or_init(|| {
        let read = |text: &str| serde_json::from_str(text).unwrap_or_default();
        [
            read(include_str!("../data/convention_tags/item.json")),
            read(include_str!("../data/convention_tags/block.json")),
            read(include_str!("../data/convention_tags/fluid.json")),
            read(include_str!("../data/convention_tags/entity_type.json")),
            read(include_str!("../data/convention_tags/biome.json")),
        ]
    });
    match registry {
        "item" => &all[0],
        "block" => &all[1],
        "fluid" => &all[2],
        "entity_type" => &all[3],
        "biome" => &all[4],
        _ => &NONE,
    }
}

/// The built-in tags of `registry` as tag-file layers, keyed `c:<path>`. Every entry is optional,
/// as NeoForge's own datagen'd tags are for another game version's registry: one this build's
/// registry lacks adds nothing instead of emptying the tag.
pub fn layers(registry: &str) -> impl Iterator<Item = (String, serde_json::Value)> {
    tags(registry).iter().map(|(path, values)| {
        let values: Vec<_> = values
            .iter()
            .map(|id| serde_json::json!({ "id": id, "required": false }))
            .collect();
        (format!("c:{path}"), serde_json::json!({ "values": values }))
    })
}

#[cfg(test)]
mod tests {
    use crate::items::load_tag_lists;
    use horizon_world::loot::PackOverlay;

    /// Without a mod only the built-in tags exist; a content mod's own `c` file merges with them.
    #[test]
    fn convention_tags_load_without_a_mod_and_merge_with_a_mods() {
        let root = std::env::temp_dir().join(format!("horizon-c-tags-{}", std::process::id()));
        let dir = root.join("data/c/tags/item/ingots");
        std::fs::create_dir_all(&dir).unwrap();
        let bare = std::env::temp_dir().join(format!("horizon-c-tags-bare-{}", std::process::id()));
        std::fs::create_dir_all(&bare).unwrap();
        let none = load_tag_lists(&bare, "item", &PackOverlay::NONE).unwrap();
        assert_eq!(none["c:ingots/iron"], ["minecraft:iron_ingot"]);
        assert!(none["c:ingots"].contains(&"minecraft:gold_ingot".to_owned()));
        assert_eq!(none["c:rods/wooden"], ["minecraft:stick"]);
        let blocks = load_tag_lists(&bare, "block", &PackOverlay::NONE).unwrap();
        assert_eq!(
            blocks["c:storage_blocks/raw_iron"],
            ["minecraft:raw_iron_block"]
        );
        let fluids = load_tag_lists(&bare, "fluid", &PackOverlay::NONE).unwrap();
        assert!(fluids["c:water"].contains(&"minecraft:flowing_water".to_owned()));
        std::fs::write(root.join(crate::content_namespaces::MARKER), r#"["tin"]"#).unwrap();
        std::fs::write(dir.join("iron.json"), r#"{"values":["tin:iron_bar"]}"#).unwrap();
        let merged = load_tag_lists(&root, "item", &PackOverlay::NONE).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(&bare).unwrap();
        assert_eq!(
            merged["c:ingots/iron"],
            ["minecraft:iron_ingot", "tin:iron_bar"]
        );
        assert!(merged["c:ingots"].contains(&"tin:iron_bar".to_owned()));
    }

    #[test]
    fn the_data_parses_and_every_included_c_tag_exists() {
        for registry in ["item", "block", "fluid", "entity_type"] {
            let table = super::tags(registry);
            assert!(!table.is_empty(), "{registry}");
            for (path, values) in table {
                for value in values {
                    if let Some(inner) = value.strip_prefix("#c:") {
                        assert!(
                            table.contains_key(inner),
                            "{registry} {path} includes {inner}"
                        );
                    }
                }
            }
        }
    }
}
