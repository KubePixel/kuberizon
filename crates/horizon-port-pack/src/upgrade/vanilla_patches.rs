//! Vanilla's patch features of 1.21.11. 26.3 split each into a feature of one plant and the
//! placement modifiers that try it, so a pack's placed feature on `minecraft:patch_grass`
//! names `minecraft:grass` and carries the tries itself, as vanilla's own placed features do.
//! Some kept their name, and place one plant where they placed a patch.
//!
//! shortcut: kelp, seagrass, sea pickle, glowstone, basalt pillar, desert well and vine
//! features lost their search or ground test to the placement too, each in its own way; add
//! them when a pack's placed feature names one.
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

/// The 26.3 feature of vanilla's 1.21.11 patch `id`, and the modifiers its placement ends in.
pub(super) fn split(id: &str) -> Option<(String, Vec<Value>)> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let (_, feature, tries, xz, y, on) = PATCHES.iter().find(|p| p.0 == name)?;
    let (xz, y) = (spread(i64::from(*xz)), spread(i64::from(*y)));
    let only = |predicate: Value| json!({"type": "minecraft:block_predicate_filter", "predicate": predicate});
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
