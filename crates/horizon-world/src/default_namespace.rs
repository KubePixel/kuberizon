//! `Identifier.CODEC` reads an id without a namespace as `minecraft:`'s. The readers of loot
//! and worldgen files compare whole ids, so those files get their namespaces here, once, as
//! they load.
use serde_json::Value;

/// Loot, predicate and enchantment fields whose text, or every text of whose list, is an id
/// or a `#tag`. A text that is no id (SNBT, a sentence) stays.
const LOOT: [&str; 35] = [
    "attribute",
    "block",
    "blocks",
    "component",
    "condition",
    "damage_type",
    "decoration",
    "destination",
    "dimension",
    "enchantment",
    "enchantments",
    "entity_type",
    "exclude",
    "exclusive_set",
    "fluids",
    "formula",
    "functions",
    "id",
    "immune_blocks",
    "include",
    "item",
    "items",
    "minecraft:entity_type",
    "modifier",
    "options",
    "primary_items",
    "random_sequence",
    "sound",
    "storage",
    "supported_items",
    "term",
    "terms",
    "to_apply",
    "trigger_game_event",
    "type",
];
/// The same of the worldgen files: the fields vanilla's own files write ids in.
const WORLDGEN: [&str; 101] = [
    "accepted_neighbors",
    "alias",
    "base_block",
    "below_trunk_provider",
    "biome",
    "biome_is",
    "biomes",
    "block",
    "block_provider",
    "blocks",
    "can_be_placed_on",
    "can_grow_through",
    "cannot_place_on",
    "cannot_replace",
    "carvers",
    "chunk_surface_level",
    "contents",
    "continents",
    "coordinate",
    "data",
    "decor_state",
    "default",
    "default_block",
    "default_fluid",
    "default_state",
    "density",
    "depth",
    "element_type",
    "erosion",
    "fallback",
    "feature",
    "features",
    "filler_block",
    "filler_gap",
    "final_density",
    "fluids",
    "fossil_processors",
    "fossil_structures",
    "function",
    "hat_state",
    "high_states",
    "id",
    "if_true",
    "inner_placements",
    "input",
    "invalid_blocks",
    "left",
    "location",
    "loot_table",
    "low_states",
    "material_rule",
    "muddy_roots_in",
    "noise",
    "ore_block",
    "other_set",
    "output_state",
    "overlay_processors",
    "overlay_structures",
    "pointed_block",
    "predicate_type",
    "preferred_biomes",
    "preset",
    "processor_type",
    "processors",
    "provider",
    "random_name",
    "raw_ore_block",
    "replaceable",
    "replaceable_blocks",
    "result_state",
    "richness",
    "ridges",
    "right",
    "rim",
    "root_replaceable",
    "rottable_blocks",
    "second",
    "sequence",
    "settings",
    "shift_x",
    "shift_z",
    "start_jigsaw_name",
    "start_pool",
    "state",
    "states",
    "stem_state",
    "structure",
    "structure_overrides",
    "structures",
    "surface_level",
    "tag",
    "target",
    "temperature",
    "then_run",
    "to_place",
    "type",
    "valid_base_block",
    "valid_blocks",
    "value",
    "vegetation",
    "when_out_of_range",
];
/// Fields whose keys are ids. (A biome's `effects` is a plain record.)
const LOOT_KEYED: [&str; 10] = [
    "components",
    "direct_entity",
    "effects",
    "enchantments",
    "minecraft:components",
    "minecraft:passenger",
    "minecraft:vehicle",
    "predicates",
    "source_entity",
    "toggles",
];
const WORLDGEN_KEYED: [&str; 2] = ["attributes", "spawn_costs"];
/// Fields that hold no ids, or ids their own reader completes: block properties, NBT, the
/// values of item components, text, and the particle positions, whose `type` is a plain name.
const OPAQUE: [&str; 16] = [
    "Properties",
    "components",
    "custom_data",
    "description",
    "horizontal_position",
    "lore",
    "minecraft:components",
    "minecraft:custom_data",
    "name",
    "nbt",
    "output_nbt",
    "pages",
    "properties",
    "tag",
    "title",
    "vertical_position",
];

/// A kind of file: its id fields and the fields keyed by ids.
#[derive(Clone, Copy)]
struct Fields(&'static [&'static str], &'static [&'static str]);

/// `id` with the default namespace, or `None` when it has one or is no id. `#` is a tag's and
/// `!` a component's that a patch removes.
fn complete(id: &str) -> Option<String> {
    let (tag, id) = id.split_at(usize::from(id.starts_with(['#', '!'])));
    if id.is_empty() || (id.contains(':') && !id.starts_with(':')) {
        return None;
    }
    let (namespace, path) = crate::datafix::identifier(id)?;
    Some(format!("{tag}{namespace}:{path}"))
}

/// Completes the ids of a loot table, item modifier, predicate or enchantment. An object of
/// a mod's `type` stays as written: only the mod knows its fields.
pub fn complete_loot(value: &mut Value) {
    complete_in(value, Fields(&LOOT, &LOOT_KEYED));
}

/// [`complete_loot`] for a file of a worldgen registry.
pub fn complete_worldgen(value: &mut Value) {
    complete_in(value, Fields(&WORLDGEN, &WORLDGEN_KEYED));
}

fn complete_in(value: &mut Value, fields: Fields) {
    match value {
        Value::Array(list) => list.iter_mut().for_each(|child| complete_in(child, fields)),
        Value::Object(map) => {
            if let Some(kind) = map.get_mut("type") {
                complete_field(kind, fields);
            }
            let kind = map.get("type").and_then(Value::as_str).unwrap_or_default();
            if !kind.is_empty() && !kind.starts_with("minecraft:") {
                return;
            }
            // Fields that hold an id only under some types.
            let named = match kind {
                "minecraft:item" | "minecraft:dynamic" => "name",
                "minecraft:loot_table" => "value",
                "minecraft:summon_entity" => "entity",
                _ => "",
            };
            let entity = kind == "minecraft:entity_properties";
            for (key, child) in map.iter_mut() {
                let key = key.as_str();
                // A loot `state` maps property names, a worldgen one is a block state.
                let properties = key == "state" && child.get("id").is_none();
                if fields.1.contains(&key) || entity && key == "predicate" {
                    complete_keys(child);
                }
                if !child.is_string() && (OPAQUE.contains(&key) || properties) {
                    continue;
                }
                if key == named || fields.0.contains(&key) {
                    complete_field(child, fields);
                } else {
                    complete_in(child, fields);
                }
            }
        }
        _ => {}
    }
}

/// An id, a list of them (nested, as a biome's `features`), or what stands inline for one.
fn complete_field(value: &mut Value, fields: Fields) {
    match value {
        Value::String(id) => {
            if let Some(whole) = complete(id) {
                *id = whole;
            }
        }
        Value::Array(list) => list
            .iter_mut()
            .for_each(|child| complete_field(child, fields)),
        _ => complete_in(value, fields),
    }
}

fn complete_keys(value: &mut Value) {
    let Value::Object(map) = value else { return };
    if map.keys().all(|key| complete(key).is_none()) {
        return;
    }
    *map = std::mem::take(map)
        .into_iter()
        .map(|(key, child)| (complete(&key).unwrap_or(key), child))
        .collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_take_the_default_namespace_and_other_text_stays() {
        let mut table = json!({"type": "chest", "pools": [{"rolls": {"type": "uniform", "min": 1, "max": 2},
            "entries": [
                {"type": "item", "name": "bow", "condition": ["tool/x", {"type": "match_tool",
                    "predicate": {"items": "#axes", "components": {"damage": 0}, "predicates": {"enchantments": [{"enchantments": "luck"}]}}}],
                 "modifier": [{"type": "set_name", "name": {"type": "text", "text": "a"}},
                    {"type": "set_name", "name": "plain"},
                    {"type": "set_enchantments", "enchantments": {"sharpness": 1}},
                    {"type": "set_custom_data", "tag": "{id:1}"},
                    {"type": "set_custom_data", "tag": {"id": "mine"}},
                    {"type": "set_components", "components": {"custom_data": {"type": "mine"}, "!food": {}, "m:own": 1, "!m:own2": {}}},
                    {"type": "set_contents", "component": "container", "entries": []},
                    {"type": "m:own", "id": "mine"}]},
                {"type": "loot_table", "value": "chests/a"},
                {"type": "loot_table", "value": {"type": "chest", "pools": []}}],
            "condition": {"type": "entity_properties", "entity": "this", "predicate": {"entity_type": "cow"}},
            "conditions": [{"type": "match_block", "blocks": "oak_slab", "state": {"type": "double"}}]}]});
        complete_loot(&mut table);
        assert_eq!(
            table,
            json!({"type": "minecraft:chest", "pools": [{"rolls": {"type": "minecraft:uniform", "min": 1, "max": 2},
            "entries": [
                {"type": "minecraft:item", "name": "minecraft:bow", "condition": ["minecraft:tool/x", {"type": "minecraft:match_tool",
                    "predicate": {"items": "#minecraft:axes", "components": {"minecraft:damage": 0}, "predicates": {"minecraft:enchantments": [{"enchantments": "minecraft:luck"}]}}}],
                 "modifier": [{"type": "minecraft:set_name", "name": {"type": "text", "text": "a"}},
                    {"type": "minecraft:set_name", "name": "plain"},
                    {"type": "minecraft:set_enchantments", "enchantments": {"minecraft:sharpness": 1}},
                    {"type": "minecraft:set_custom_data", "tag": "{id:1}"},
                    {"type": "minecraft:set_custom_data", "tag": {"id": "mine"}},
                    {"type": "minecraft:set_components", "components": {"minecraft:custom_data": {"type": "mine"}, "!minecraft:food": {}, "m:own": 1, "!m:own2": {}}},
                    {"type": "minecraft:set_contents", "component": "minecraft:container", "entries": []},
                    {"type": "m:own", "id": "mine"}]},
                {"type": "minecraft:loot_table", "value": "minecraft:chests/a"},
                {"type": "minecraft:loot_table", "value": {"type": "minecraft:chest", "pools": []}}],
            "condition": {"type": "minecraft:entity_properties", "entity": "this", "predicate": {"minecraft:entity_type": "minecraft:cow"}},
            "conditions": [{"type": "minecraft:match_block", "blocks": "minecraft:oak_slab", "state": {"type": "double"}}]}]})
        );
    }

    #[test]
    fn worldgen_ids_take_the_default_namespace() {
        let mut structure = json!({"type": "jigsaw", "biomes": ["mangrove_swamp"], "start_pool": "a/b",
            "step": "surface_structures", "terrain_adaptation": "beard_thin",
            "start_height": {"type": "uniform", "min_inclusive": {"above_bottom": 1}},
            "spawn_overrides": {"monster": {"bounding_box": "full", "spawns": [{"type": "slime"}]}},
            "effects": {"attributes": {"visual/fog_color": {"modifier": "multiply", "argument": "#685f70"}}},
            "to_place": {"type": "simple", "state": {"id": "oak_slab", "properties": {"type": "double"}}}});
        complete_worldgen(&mut structure);
        assert_eq!(
            structure,
            json!({"type": "minecraft:jigsaw", "biomes": ["minecraft:mangrove_swamp"], "start_pool": "minecraft:a/b",
            "step": "surface_structures", "terrain_adaptation": "beard_thin",
            "start_height": {"type": "minecraft:uniform", "min_inclusive": {"above_bottom": 1}},
            "spawn_overrides": {"monster": {"bounding_box": "full", "spawns": [{"type": "minecraft:slime"}]}},
            "effects": {"attributes": {"minecraft:visual/fog_color": {"modifier": "multiply", "argument": "#685f70"}}},
            "to_place": {"type": "minecraft:simple", "state": {"id": "minecraft:oak_slab", "properties": {"type": "double"}}}})
        );
        let mut own = json!({"type": "m:own", "size": "big", "part": {"type": "wide"}});
        let before = own.clone();
        complete_worldgen(&mut own);
        assert_eq!(own, before);
    }

    /// Vanilla writes every id whole: completing its files changes none of them.
    #[test]
    fn vanillas_files_stay_as_they_are() {
        let Some(root) = std::env::var_os("HORIZON_RESOURCES").map(std::path::PathBuf::from) else {
            eprintln!("skipping: no HORIZON_RESOURCES");
            return;
        };
        let mut checked = 0;
        let mut check = |name: String, value: Value, complete: fn(&mut Value)| {
            let mut whole = value.clone();
            complete(&mut whole);
            assert_eq!(whole, value, "{name}");
            checked += 1;
        };
        for kind in ["loot_table", "item_modifier", "predicate", "enchantment"] {
            let files = crate::damage_source::resource_files(&root, kind).unwrap();
            for (id, bytes) in files {
                let value = serde_json::from_slice(&bytes).unwrap();
                check(format!("{kind} {id}"), value, complete_loot);
            }
        }
        for bundle in std::fs::read_dir(root.join("worldgen")).unwrap() {
            let path = bundle.unwrap().path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let bundle: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            for (id, json) in bundle.as_object().into_iter().flatten() {
                let value = json
                    .as_str()
                    .and_then(|text| serde_json::from_str(text).ok());
                if let Some(value) = value {
                    check(format!("{} {id}", path.display()), value, complete_worldgen);
                }
            }
        }
        assert!(checked > 3000, "{checked}");
    }
}
