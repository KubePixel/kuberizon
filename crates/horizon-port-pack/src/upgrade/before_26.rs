//! What a data file written for 1.21.11 or older means where 26.x reads the same words
//! otherwise: tags 26.1 renamed or cut, and ids that were always a tag's.
use super::full_id;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Tags of 1.21.11 and the 26.3 tag with the same members. `#minecraft:dirt` is still there
/// for blocks, without grass, podzol, mycelium, mud and moss.
const TAGS: [(&str, &str); 15] = [
    ("bamboo_plantable_on", "supports_bamboo"),
    ("big_dripleaf_placeable", "supports_big_dripleaf"),
    ("concrete_powder", "concrete_powders"),
    ("convertable_to_mud", "convertible_to_mud"),
    ("dirt", "substrate_overworld"),
    ("dry_vegetation_may_place_on", "supports_dry_vegetation"),
    (
        "mushroom_grow_block",
        "overrides_mushroom_light_requirement",
    ),
    ("on_jungle_explorer_maps", "on_jungle_pyramid_maps"),
    ("on_ocean_explorer_maps", "on_ocean_monument_maps"),
    ("on_swamp_explorer_maps", "on_swamp_hut_maps"),
    ("on_trial_chambers_maps", "on_buried_trial_chambers_maps"),
    ("on_woodland_explorer_maps", "on_woodland_mansion_maps"),
    ("small_dripleaf_placeable", "supports_small_dripleaf"),
    ("snow_layer_can_survive_on", "support_override_snow_layer"),
    ("snow_layer_cannot_survive_on", "cannot_support_snow_layer"),
];

/// Block tags 26.3 has no match for, with the members 1.21.11 gave them.
const GONE: [(&str, &[&str]); 2] = [
    (
        "overworld_carver_replaceables",
        &[
            "#minecraft:base_stone_overworld",
            "#minecraft:substrate_overworld",
            "#minecraft:sand",
            "#minecraft:terracotta",
            "#minecraft:iron_ores",
            "#minecraft:copper_ores",
            "#minecraft:snow",
            "minecraft:water",
            "minecraft:gravel",
            "minecraft:suspicious_gravel",
            "minecraft:sandstone",
            "minecraft:red_sandstone",
            "minecraft:calcite",
            "minecraft:packed_ice",
            "minecraft:raw_iron_block",
            "minecraft:raw_copper_block",
        ],
    ),
    (
        "nether_carver_replaceables",
        &[
            "#minecraft:base_stone_overworld",
            "#minecraft:base_stone_nether",
            "#minecraft:substrate_overworld",
            "#minecraft:nylium",
            "#minecraft:wart_blocks",
            "minecraft:soul_sand",
            "minecraft:soul_soil",
        ],
    ),
];

/// The folders under `data/<ns>/` whose JSON files [`upgrade`] reads.
const FOLDERS: [&str; 7] = [
    "advancement/",
    "enchantment/",
    "item_modifier/",
    "loot_table/",
    "predicate/",
    "tags/",
    "worldgen/",
];

/// Whether `rest` (a path under `data/<ns>/`) is a file [`upgrade`] changes. An item tag's
/// `#minecraft:dirt` is the item tag, which 26.3 has no old form of.
pub(crate) fn reads(rest: &str) -> bool {
    rest.ends_with(".json")
        && !rest.starts_with("tags/item/")
        && FOLDERS.iter().any(|folder| rest.starts_with(folder))
}

/// The 26.3 path of a file that adds to a vanilla tag 26.1 renamed.
pub(crate) fn tag_file(name: &str) -> Option<String> {
    let rest = name.strip_prefix("data/minecraft/tags/")?;
    let (registry, tag) = rest.rsplit_once('/')?;
    let tag = tag.strip_suffix(".json")?;
    if (registry, tag) == ("item", "dyeable") {
        return Some("data/minecraft/tags/item/cauldron_can_remove_dye.json".to_owned());
    }
    if tag == "dirt" || !["block", "worldgen/structure"].contains(&registry) {
        return None;
    }
    let (_, new) = TAGS.iter().find(|(old, _)| *old == tag)?;
    Some(format!("data/minecraft/tags/{registry}/{new}.json"))
}

/// Rewrites a file of 1.21.11 or older in place; whether it changed. The names of the tags
/// it needs that 26.3 has not go to `gone` ([`gone_tag`]).
pub(crate) fn upgrade(v: &mut Value, gone: &mut BTreeSet<&'static str>) -> bool {
    match v {
        Value::String(id) => match id.strip_prefix('#').and_then(|tag| renamed(tag, gone)) {
            Some(new) => {
                *id = format!("#{new}");
                true
            }
            None => false,
        },
        Value::Array(list) => list.iter_mut().fold(false, |c, x| upgrade(x, gone) | c),
        Value::Object(o) => {
            let mut changed = false;
            // A damage predicate's tag, always one in 1.21.11.
            if o.len() == 2
                && o.get("expected").is_some_and(Value::is_boolean)
                && let Some(Value::String(id)) = o.get_mut("id")
            {
                changed |= as_tag(id);
            }
            let kind = ["type", "function"]
                .iter()
                .find_map(|k| o.get(*k)?.as_str())
                .map(full_id);
            if kind.as_deref() == Some("minecraft:exploration_map")
                && let Some(Value::String(id)) = o.get_mut("destination")
            {
                changed |= as_tag(id);
            }
            // `MapColorComponentRemovalFix`.
            if let Some(Value::Object(components)) = o.get_mut("components") {
                let before = components.len();
                components.retain(|name, _| full_id(name.trim_start_matches('!')) != MAP_COLOR);
                changed |= components.len() != before;
            }
            for (key, child) in o.iter_mut() {
                match child {
                    Value::String(tag) if key == "tag" => {
                        if let Some(new) = renamed(tag, gone) {
                            *tag = new;
                            changed = true;
                        }
                    }
                    // Item sets: the item tag `dirt`, not the block's.
                    _ if key == "items" || key == "item" => {}
                    _ => changed |= upgrade(child, gone),
                }
            }
            changed
        }
        _ => false,
    }
}

const MAP_COLOR: &str = "minecraft:map_color";

fn as_tag(id: &mut String) -> bool {
    let plain = !id.starts_with('#');
    if plain {
        id.insert(0, '#');
    }
    plain
}

fn renamed(tag: &str, gone: &mut BTreeSet<&'static str>) -> Option<String> {
    let id = full_id(tag);
    let name = id.strip_prefix("minecraft:")?;
    if let Some((old, _)) = GONE.iter().find(|(old, _)| *old == name) {
        gone.insert(old);
    }
    let (_, new) = TAGS.iter().find(|(old, _)| *old == name)?;
    Some(format!("minecraft:{new}"))
}

/// The path and the file that give 26.3 a tag of [`GONE`] back.
pub(crate) fn gone_tag(name: &str) -> (String, Value) {
    let members = GONE
        .iter()
        .find(|(old, _)| *old == name)
        .map_or(&[][..], |(_, m)| *m);
    (
        format!("data/minecraft/tags/block/{name}.json"),
        json!({ "values": members }),
    )
}

/// An item definition without the tint source `minecraft:map_color`, which 26.3 refuses: the
/// colour it gave an item with no such component. Whether it had one.
pub(crate) fn tints(v: &mut Value) -> bool {
    match v {
        Value::Array(list) => list.iter_mut().fold(false, |c, x| tints(x) | c),
        Value::Object(o) => {
            if o.get("type")
                .and_then(Value::as_str)
                .map(full_id)
                .as_deref()
                == Some(MAP_COLOR)
            {
                let color = o.get("default").cloned().unwrap_or(json!(-1));
                *v = json!({"type": "minecraft:constant", "value": color});
                return true;
            }
            o.values_mut().fold(false, |c, x| tints(x) | c)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_words_take_their_26_3_form() {
        let mut gone = BTreeSet::new();
        let mut v = json!({
            "a": ["#minecraft:dirt", "minecraft:dirt", "#dirt", "#example:dirt"],
            "b": {"type": "minecraft:matching_block_tag", "tag": "minecraft:small_dripleaf_placeable"},
            "c": {"tag": "minecraft:overworld_carver_replaceables"},
            "d": {"items": "#minecraft:dirt"},
            "e": {"tags": [{"id": "minecraft:is_fall", "expected": true}]},
            "f": {"function": "exploration_map", "destination": "minecraft:on_ocean_explorer_maps"},
            "g": {"function": "set_components", "components": {"minecraft:map_color": 3, "minecraft:rarity": "rare"}}
        });
        assert!(upgrade(&mut v, &mut gone));
        assert_eq!(
            v,
            json!({
                "a": ["#minecraft:substrate_overworld", "minecraft:dirt", "#minecraft:substrate_overworld", "#example:dirt"],
                "b": {"type": "minecraft:matching_block_tag", "tag": "minecraft:supports_small_dripleaf"},
                "c": {"tag": "minecraft:overworld_carver_replaceables"},
                "d": {"items": "#minecraft:dirt"},
                "e": {"tags": [{"id": "#minecraft:is_fall", "expected": true}]},
                "f": {"function": "exploration_map", "destination": "#minecraft:on_ocean_monument_maps"},
                "g": {"function": "set_components", "components": {"minecraft:rarity": "rare"}}
            })
        );
        assert_eq!(gone, BTreeSet::from(["overworld_carver_replaceables"]));
        let (path, tag) = gone_tag("overworld_carver_replaceables");
        assert_eq!(
            path,
            "data/minecraft/tags/block/overworld_carver_replaceables.json"
        );
        assert_eq!(tag["values"].as_array().unwrap().len(), 16);
        assert_eq!(
            tag_file("data/minecraft/tags/block/convertable_to_mud.json").as_deref(),
            Some("data/minecraft/tags/block/convertible_to_mud.json")
        );
        assert_eq!(tag_file("data/minecraft/tags/block/dirt.json"), None);
        let mut item = json!({"model": {"type": "minecraft:model", "model": "example:item/a",
            "tints": [{"type": "minecraft:map_color", "default": 4603950}]}});
        assert!(tints(&mut item));
        assert_eq!(
            item["model"]["tints"],
            json!([{"type": "minecraft:constant", "value": 4603950}])
        );
    }
}
