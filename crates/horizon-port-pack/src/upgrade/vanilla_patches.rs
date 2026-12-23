//! Vanilla's patch features of 1.21.11. 26.3 split each into a feature of one plant and the
//! placement modifiers that try it, so a pack's placed feature on `minecraft:patch_grass`
//! names `minecraft:grass` and carries the tries itself, as vanilla's own placed features do.
//! Some kept their name, and place one plant where they placed a patch. Kelp, seagrass, sea
//! pickles, glowstone, basalt pillars, desert wells and the nether's vines kept theirs too, and
//! lost their search and ground test to the placement ([`search`]). `minecraft:vines` still
//! does its own.
use serde_json::{Value, json};

/// Where one try of a patch may place its plant.
#[derive(Clone, Copy)]
enum On {
    Air,
    Block(&'static str),
    Survives(&'static str),
    BesideWater,
    Replaceable,
    NotPodzol,
    /// Air, and the whole patch only where its origin stands on nylium.
    Nylium,
}
use On::{Air, BesideWater, Block, NotPodzol, Nylium, Replaceable, Survives};
const GRASS: On = Block("minecraft:grass_block");

/// 1.21.11's feature, 26.3's, the tries, the spread in x and z, the spread in y, the ground.
const PATCHES: [(&str, &str, i32, i32, i32, On); 35] = [
    (
        "crimson_forest_vegetation",
        "crimson_forest_vegetation",
        64,
        7,
        3,
        Nylium,
    ),
    ("flower_cherry", "flower_cherry", 96, 6, 2, Air),
    ("flower_default", "flower_default", 64, 7, 3, Air),
    (
        "flower_flower_forest",
        "flower_flower_forest",
        96,
        6,
        2,
        Air,
    ),
    ("flower_meadow", "flower_meadow", 96, 6, 2, Air),
    ("flower_plain", "flower_plain", 64, 6, 2, Air),
    ("flower_swamp", "flower_swamp", 64, 6, 2, Air),
    ("nether_sprouts", "nether_sprouts", 64, 7, 3, Nylium),
    (
        "patch_fire",
        "patch_fire",
        96,
        7,
        3,
        Block("minecraft:netherrack"),
    ),
    (
        "patch_soul_fire",
        "patch_soul_fire",
        96,
        7,
        3,
        Block("minecraft:soul_soil"),
    ),
    (
        "warped_forest_vegetation",
        "warped_forest_vegetation",
        64,
        7,
        3,
        Nylium,
    ),
    ("pale_forest_flowers", "pale_forest_flower", 96, 7, 3, Air),
    ("patch_berry_bush", "berry_bush", 96, 7, 3, GRASS),
    ("patch_brown_mushroom", "brown_mushroom", 96, 7, 3, Air),
    ("patch_bush", "bush", 24, 5, 3, Air),
    (
        "patch_cactus",
        "cactus",
        10,
        7,
        3,
        Survives("minecraft:cactus"),
    ),
    ("patch_crimson_roots", "crimson_roots", 96, 7, 3, Air),
    ("patch_dead_bush", "dead_bush", 4, 7, 3, Air),
    ("patch_dry_grass", "dry_grass", 64, 7, 3, Air),
    ("patch_firefly_bush", "firefly_bush", 20, 4, 3, Air),
    ("patch_grass", "grass", 32, 7, 3, Air),
    ("patch_grass_jungle", "grass_jungle", 32, 7, 3, NotPodzol),
    ("patch_grass_meadow", "grass", 16, 7, 3, Air),
    ("patch_large_fern", "large_fern", 96, 7, 3, Air),
    ("patch_leaf_litter", "leaf_litter", 32, 7, 3, GRASS),
    ("patch_melon", "melon", 64, 7, 3, Replaceable),
    ("patch_pumpkin", "pumpkin", 96, 7, 3, GRASS),
    ("patch_red_mushroom", "red_mushroom", 96, 7, 3, Air),
    ("patch_sugar_cane", "sugar_cane", 20, 4, 0, BesideWater),
    ("patch_sunflower", "sunflower", 96, 7, 3, Air),
    ("patch_taiga_grass", "taiga_grass", 32, 7, 3, Air),
    ("patch_tall_grass", "tall_grass", 96, 7, 3, Air),
    ("patch_waterlily", "waterlily", 10, 7, 3, Air),
    ("wildflowers_birch_forest", "wildflower", 64, 6, 2, Air),
    ("wildflowers_meadow", "wildflower", 8, 6, 2, Air),
];

fn ground(on: On) -> Value {
    let air = json!({"type": "minecraft:matching_block_tag", "tag": "minecraft:air"});
    let below = |block: &str| json!({"type": "minecraft:matching_blocks", "blocks": block, "offset": [0, -1, 0]});
    let survives = |state: &str| json!({"type": "minecraft:would_survive", "state": state});
    let all = |list: Value| json!({"type": "minecraft:all_of", "predicates": list});
    match on {
        Air | Nylium => air,
        Block(block) => all(json!([air, below(block)])),
        Survives(state) => all(json!([air, survives(state)])),
        BesideWater => {
            let water = |x: i32, z: i32| {
                json!({"type": "minecraft:matching_fluids",
                    "fluids": ["minecraft:water", "minecraft:flowing_water"], "offset": [x, -1, z]})
            };
            all(json!([air, survives("minecraft:sugar_cane"),
                {"type": "minecraft:any_of",
                    "predicates": [water(1, 0), water(-1, 0), water(0, 1), water(0, -1)]}]))
        }
        Replaceable => all(json!([{"type": "minecraft:replaceable"},
            {"type": "minecraft:matching_fluids", "fluids": "minecraft:empty"},
            below("minecraft:grass_block")])),
        NotPodzol => all(json!([air,
            {"type": "minecraft:not", "predicate": below("minecraft:podzol")}])),
    }
}

/// A placement modifier's offset from `-n` to `n` in one axis, as a patch drew it
/// (`nextInt(n + 1) - nextInt(n + 1)`).
pub(super) fn spread(n: i64) -> Value {
    json!({"type": "minecraft:trapezoid", "min": -n, "max": n, "plateau": 0})
}

fn only(predicate: Value) -> Value {
    json!({"type": "minecraft:block_predicate_filter", "predicate": predicate})
}

/// Vanilla's 1.21.11 features of the types [`search`] knows, with their type.
const SEARCHING: [(&str, &str); 11] = [
    ("basalt_pillar", "basalt_pillar"),
    ("desert_well", "desert_well"),
    ("glowstone_extra", "glowstone_blob"),
    ("kelp", "kelp"),
    ("sea_pickle", "sea_pickle"),
    ("seagrass_mid", "seagrass"),
    ("seagrass_short", "seagrass"),
    ("seagrass_slightly_less_short", "seagrass"),
    ("seagrass_tall", "seagrass"),
    ("twisting_vines", "twisting_vines"),
    ("weeping_vines", "weeping_vines"),
];

/// What a 1.21.11 feature of type `kind` did before it placed anything, as the modifiers
/// vanilla's own 26.3 placements do it with: its tries, its search and its ground test.
pub(super) fn search(kind: &str, config: &Value) -> Option<Vec<Value>> {
    let int = |key: &str, default: i64| config.get(key).and_then(Value::as_i64).unwrap_or(default);
    let air = || json!({"type": "minecraft:matching_block_tag", "tag": "minecraft:air"});
    let not = |predicate: Value| json!({"type": "minecraft:not", "predicate": predicate});
    let water = || json!({"type": "minecraft:matching_blocks", "blocks": "minecraft:water"});
    let beside = |blocks: &[&str], y: i32| json!({"type": "minecraft:matching_blocks", "blocks": blocks, "offset": [0, y, 0]});
    let all = |list: Value| only(json!({"type": "minecraft:all_of", "predicates": list}));
    let count = |n: Value| json!({"type": "minecraft:count", "count": n});
    let offset =
        |xz: Value, y: Value| json!({"type": "minecraft:offset", "x": xz.clone(), "y": y, "z": xz});
    let floor = json!({"type": "minecraft:heightmap", "heightmap": "OCEAN_FLOOR"});
    // Down to the first block that is not air, 32 blocks at most (26.3's limit).
    let ground = json!({"type": "minecraft:environment_scan", "direction_of_search": "down",
        "max_steps": 32, "target_condition": not(air())});
    Some(match kind {
        "kelp" => vec![
            floor,
            all(json!([water(),
                {"type": "minecraft:matching_blocks", "blocks": "minecraft:water", "offset": [0, 1, 0]},
                {"type": "minecraft:has_sturdy_face", "direction": "up", "offset": [0, -1, 0]},
                not(json!({"type": "minecraft:matching_block_tag", "offset": [0, -1, 0],
                    "tag": "minecraft:cannot_support_kelp"}))])),
        ],
        "seagrass" => vec![offset(spread(7), spread(0)), floor, only(water())],
        "sea_pickle" => vec![
            count(config.get("count").cloned().unwrap_or(json!(20))),
            offset(spread(7), spread(0)),
            floor,
            only(water()),
        ],
        "glowstone_blob" => vec![all(json!([
            air(),
            beside(
                &[
                    "minecraft:netherrack",
                    "minecraft:basalt",
                    "minecraft:blackstone"
                ],
                1
            )
        ]))],
        "basalt_pillar" => vec![all(json!([
            air(),
            not(
                json!({"type": "minecraft:matching_block_tag", "offset": [0, 1, 0], "tag": "minecraft:air"})
            )
        ]))],
        "desert_well" => vec![
            offset(json!(0), json!(1)),
            ground,
            all(
                json!([{"type": "minecraft:matching_blocks", "blocks": "minecraft:sand"},
                {"type": "minecraft:volume_match", "match": not(air()), "max": [2, -1, 2], "min": [-2, -2, -2]}]),
            ),
        ],
        "weeping_vines" => vec![all(json!([
            air(),
            beside(&["minecraft:netherrack", "minecraft:nether_wart_block"], 1)
        ]))],
        "twisting_vines" => {
            let on = all(json!([
                air(),
                beside(
                    &[
                        "minecraft:netherrack",
                        "minecraft:warped_nylium",
                        "minecraft:warped_wart_block"
                    ],
                    -1
                )
            ]));
            let (w, h) = (int("spread_width", 8), int("spread_height", 4));
            let around = |n: i64| json!({"type": "minecraft:uniform", "min_inclusive": -n, "max_inclusive": n});
            vec![
                on.clone(),
                count(json!(w * w)),
                offset(around(w), around(h)),
                offset(json!(0), json!(-1)),
                ground,
                offset(json!(0), json!(1)),
                on,
            ]
        }
        _ => return None,
    })
}

/// A pack's own 1.21.11 feature of a type [`search`] knows, in 26.3's form: what vanilla's
/// feature of the type places, tried as the type tried it.
pub(super) fn searching(kind: &str, config: &Value) -> Option<Value> {
    let state = |id: &str| json!({"id": id});
    let placed = match kind {
        "seagrass" => {
            let tall = (config["probability"].as_f64().unwrap_or(0.0) * 1000.0).round() as i64;
            json!({"type": "minecraft:weighted_random_selector", "features": [
                {"weight": tall, "data": {"feature": {"type": "minecraft:simple_block", "to_place":
                    {"id": "minecraft:tall_seagrass", "properties": {"half": "lower"}}},
                    "placement": [only(json!({"type": "minecraft:matching_blocks",
                        "blocks": "minecraft:water", "offset": [0, 1, 0]}))]}},
                {"weight": 1000 - tall, "data": {"feature": {"type": "minecraft:simple_block",
                    "to_place": state("minecraft:seagrass")}, "placement": []}}]})
        }
        "twisting_vines" => {
            let max = config["max_height"].as_i64().unwrap_or(8);
            let height = |min: i64, max: i64| json!({"type": "minecraft:uniform", "min_inclusive": min, "max_inclusive": max});
            json!({"type": "minecraft:block_column", "direction": "up", "prioritize_tip": true,
                "allowed_placement": {"type": "minecraft:matching_block_tag", "tag": "minecraft:air"},
                "layers": [
                    {"height": {"type": "minecraft:weighted_list", "distribution": [
                        {"data": height(0, max - 1), "weight": 10},
                        {"data": height(1, 2 * max - 1), "weight": 2}, {"data": 0, "weight": 3}]},
                        "provider": state("minecraft:twisting_vines_plant")},
                    {"height": 1, "provider": {"type": "minecraft:randomized_int", "property": "age",
                        "source": {"id": "minecraft:twisting_vines", "properties": {"age": "0"}},
                        "values": height(17, 25)}}]})
        }
        _ => {
            let (name, _) = SEARCHING.iter().find(|(_, k)| *k == kind)?;
            json!(format!("minecraft:{name}"))
        }
    };
    Some(json!({"type": "minecraft:simple_random_selector",
        "features": [{"feature": placed, "placement": search(kind, config)?}]}))
}

/// Whether a pack's own feature of type `kind` would name vanilla's of the same id
/// ([`searching`]), which `own` (the vanilla features the pack replaces) says is the pack's.
pub(super) fn names_itself(kind: &str, own: &std::collections::BTreeSet<String>) -> bool {
    !["seagrass", "twisting_vines"].contains(&kind)
        && SEARCHING
            .iter()
            .any(|(name, k)| *k == kind && own.contains(*name))
}

/// The 26.3 feature of vanilla's 1.21.11 patch `id`, and the modifiers its placement ends in.
pub(super) fn split(id: &str) -> Option<(String, Vec<Value>)> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    if let Some((name, kind)) = SEARCHING.iter().find(|(own, _)| *own == name) {
        return Some((format!("minecraft:{name}"), search(kind, &Value::Null)?));
    }
    let (_, feature, tries, xz, y, on) = PATCHES.iter().find(|p| p.0 == name)?;
    let (xz, y) = (spread(i64::from(*xz)), spread(i64::from(*y)));
    let mut modifiers = vec![
        json!({"type": "minecraft:count", "count": tries}),
        json!({"type": "minecraft:offset", "x": xz.clone(), "y": y, "z": xz}),
        only(ground(*on)),
    ];
    if matches!(on, Nylium) {
        let nylium = json!({"type": "minecraft:matching_block_tag",
            "tag": "minecraft:nylium", "offset": [0, -1, 0]});
        modifiers.insert(0, only(nylium));
    }
    Some((format!("minecraft:{feature}"), modifiers))
}
