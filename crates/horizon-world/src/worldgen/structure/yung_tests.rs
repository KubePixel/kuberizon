//! YUNG's API jigsaws on synthetic data: a `size` above vanilla's 20 and `yungsapi:mod_loaded` pool conditions;
//! and vanilla's with blocked jigsaws skipped, on the same data.
use super::{
    StateTransforms, StructureResources,
    jigsaw::{Draws, JigsawConfig, JigsawContext, Pools, assemble_drawing, set_blocked_skipped},
    start::{StructureKind, StructureRegistry},
};
use crate::{
    compression::Compression, heightmap::HeightmapType, registry::BlockRegistry,
    worldgen::block_feature::FeatureBlockBindings,
};
use horizon_core::{
    nbt::{Limits, NamedTag, Tag},
    random::LegacyRandom,
};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const FACINGS: [&str; 4] = ["north_up", "east_up", "south_up", "west_up"];

fn blocks() -> &'static BlockRegistry {
    let mut states = vec!["minecraft:air", "minecraft:cave_air", "minecraft:void_air"]
        .into_iter()
        .map(|n| Tag::compound([("id", Tag::String(n.into()))]))
        .collect::<Vec<_>>();
    for f in FACINGS {
        states.push(Tag::compound([
            ("id", Tag::String("minecraft:jigsaw".into())),
            (
                "properties",
                Tag::compound([("orientation", Tag::String(f.into()))]),
            ),
        ]));
    }
    let defaults = [
        ("minecraft:air", 0),
        ("minecraft:cave_air", 1),
        ("minecraft:void_air", 2),
        ("minecraft:jigsaw", 3),
    ];
    Box::leak(Box::new(
        BlockRegistry::from_nbt(&Tag::compound([
            ("DataVersion", Tag::Int(crate::DATA_VERSION)),
            ("states", Tag::List(states)),
            (
                "defaults",
                Tag::Compound(
                    defaults
                        .iter()
                        .map(|(n, i)| ((*n).into(), Tag::Int(*i)))
                        .collect(),
                ),
            ),
        ]))
        .unwrap(),
    ))
}

/// Jigsaw states turn clockwise through `FACINGS`; the rest stay.
fn transforms() -> StateTransforms {
    let rotate: Vec<_> = (0..7)
        .map(|s| {
            if s < 3 {
                json!([s, s, s])
            } else {
                let k = s - 3;
                json!([3 + (k + 1) % 4, 3 + (k + 2) % 4, 3 + (k + 3) % 4])
            }
        })
        .collect();
    StateTransforms::from_json(
        &json!({"rotate": rotate, "mirror": vec![json!([0, 0]); 7], "full_block": vec![false; 7],
            "loot_containers": [], "block_entities": {}})
        .to_string(),
        7,
    )
    .unwrap()
}

/// A 1x1x2 corridor: `in` faces north at its start, `out` faces south at its end and asks `pool`.
fn corridor(pool: &str) -> Vec<u8> {
    let jigsaw = |z: i32, state: i32, name: &str, target: &str, pool: &str| {
        Tag::compound([
            (
                "pos",
                Tag::List(vec![Tag::Int(0), Tag::Int(0), Tag::Int(z)]),
            ),
            ("state", Tag::Int(state)),
            (
                "nbt",
                Tag::compound([
                    ("name", Tag::String(name.into())),
                    ("target", Tag::String(target.into())),
                    ("pool", Tag::String(pool.into())),
                    ("joint", Tag::String("aligned".into())),
                    ("final_state", Tag::String("minecraft:air".into())),
                ]),
            ),
        ])
    };
    let state = |f: &str| {
        Tag::compound([
            ("id", Tag::String("minecraft:jigsaw".into())),
            (
                "properties",
                Tag::compound([("orientation", Tag::String(f.into()))]),
            ),
        ])
    };
    let tag = Tag::compound([
        (
            "size",
            Tag::List(vec![Tag::Int(1), Tag::Int(1), Tag::Int(2)]),
        ),
        (
            "palette",
            Tag::List(vec![state("north_up"), state("south_up")]),
        ),
        (
            "blocks",
            Tag::List(vec![
                jigsaw(0, 0, "test:in", "test:out", "minecraft:empty"),
                jigsaw(1, 1, "test:out", "test:in", pool),
            ]),
        ),
        ("entities", Tag::List(Vec::new())),
    ]);
    let raw = horizon_core::nbt::write_named(
        &NamedTag {
            name: "".into(),
            tag,
        },
        Limits::templates(),
    )
    .unwrap();
    Compression::Gzip.encode(&raw).unwrap()
}

fn resources(mods: &[&str]) -> StructureResources {
    StructureResources::new(
        blocks(),
        transforms(),
        std::path::Path::new("unused"),
        BTreeMap::new(),
        &BTreeMap::new(),
    )
    .with_pack_templates(
        ["test:plain", "test:create"]
            .map(|t| (t.to_owned(), corridor("test:chain").into()))
            .into(),
    )
    .with_loaded_mods(mods.iter().map(|m| (*m).to_owned()).collect())
}

fn element(location: &str, condition: Option<serde_json::Value>) -> serde_json::Value {
    let mut e = json!({"element_type": "yungsapi:yung_single_element", "location": location,
        "processors": [], "projection": "rigid"});
    if let Some(c) = condition {
        e["condition"] = c;
    }
    json!({"weight": 1, "element": e})
}

fn pools(chain: Vec<serde_json::Value>) -> Pools {
    let pool = |elements: Vec<serde_json::Value>| {
        json!({"fallback": "minecraft:empty", "elements": elements}).to_string()
    };
    Pools::new(
        [
            ("test:start".into(), pool(vec![element("test:plain", None)])),
            ("test:chain".into(), pool(chain)),
            ("minecraft:empty".into(), pool(vec![])),
        ]
        .into(),
    )
}

struct Flat;
impl JigsawContext for Flat {
    fn min_y(&self) -> i32 {
        -64
    }
    fn max_y(&self) -> i32 {
        319
    }
    fn base_height(&mut self, _: i32, _: i32, _: HeightmapType) -> i32 {
        80
    }
    fn column_has_valid_biome(&mut self, _: i32, _: i32, _: i32, _: i32) -> bool {
        true
    }
}

fn layout(size: i32, pools: &Pools, mods: &[&str]) -> Option<Vec<String>> {
    layout_within(Draws::Yung, 4064, size, pools, mods)
}

fn layout_within(
    draws: Draws,
    vertical: i32,
    size: i32,
    pools: &Pools,
    mods: &[&str],
) -> Option<Vec<String>> {
    let resources = resources(mods);
    let bindings = FeatureBlockBindings::new(blocks(), BTreeSet::new()).unwrap();
    let aliases = BTreeMap::new();
    let config = JigsawConfig {
        start_pool: "test:start",
        start_jigsaw: Some("test:in"),
        max_depth: size,
        use_expansion_hack: false,
        project_to: None,
        max_distance: [116, vertical],
        aliases: &aliases,
        padding: [0, 0],
        waterlogging: false,
    };
    let (_, pieces) = assemble_drawing(
        draws,
        &config,
        &mut Flat,
        pools,
        &resources,
        &bindings,
        &mut LegacyRandom::new(5),
        [0, 80, 0],
    )?;
    Some(pieces.iter().map(|p| format!("{:?}", p.element)).collect())
}

#[test]
fn a_yung_jigsaw_of_size_46_is_a_jigsaw_and_places() {
    let def = |kind: &str| {
        json!({"type": kind, "start_pool": "test:start", "size": 46, "max_distance_from_center": 116,
            "start_height": {"type": "minecraft:constant", "value": {"absolute": 80}}})
        .to_string()
    };
    let kind_of = |kind: &str| {
        StructureRegistry::new(
            &BTreeMap::from([("test:s".to_owned(), def(kind))]),
            &BTreeMap::new(),
            BTreeMap::new(),
            &|_| Ok(BTreeSet::new()),
            &Default::default(),
        )
        .unwrap()
        .structures
        .remove(0)
        .kind
    };
    assert!(matches!(
        kind_of("yungsapi:yung_jigsaw"),
        StructureKind::Jigsaw(_)
    ));
    // Vanilla's codec still stops at 20.
    assert!(matches!(
        kind_of("minecraft:jigsaw"),
        StructureKind::Unsupported(_)
    ));
    let pieces = layout(46, &pools(vec![element("test:plain", None)]), &[]).unwrap();
    assert_eq!(pieces.len(), 47, "the start and one corridor per depth");
}

#[test]
fn an_element_of_an_absent_mod_is_never_chosen_and_one_of_a_loaded_mod_is() {
    let gated = |cond| element("test:create", Some(cond));
    let create = json!({"type": "yungsapi:mod_loaded", "modid": "create"});
    let chain = || pools(vec![gated(create.clone())]);
    // The gated element is the pool's only entry: absent, nothing is placed below the start.
    assert_eq!(layout(5, &chain(), &[]).unwrap().len(), 1);
    assert_eq!(layout(5, &chain(), &["create"]).unwrap().len(), 6);
    let not = json!({"type": "yungsapi:not", "condition": create});
    assert_eq!(layout(5, &pools(vec![gated(not)]), &[]).unwrap().len(), 6);
}

/// The start lies at y 79 under terrain at 80. With no vertical distance the bounds are y 80 alone:
/// the block before its jigsaw is outside them, but a house moved to the terrain's height fits.
/// In its own process: the setting is the whole process's.
#[test]
fn a_blocked_jigsaw_takes_no_rigid_piece_once_skipped() {
    const NAME: &str =
        "worldgen::structure::yung_tests::a_blocked_jigsaw_takes_no_rigid_piece_once_skipped";
    if std::env::var_os("HORIZON_BLOCKED_JIGSAW_TEST").is_none() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", NAME])
            .env("HORIZON_BLOCKED_JIGSAW_TEST", "1")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && text.contains("1 passed"), "{text}");
        return;
    }
    let pieces = |start: &str, house: &str, vertical: i32| {
        let pool = |projection: &str| {
            json!({"fallback": "minecraft:empty", "elements": [{"weight": 1, "element": {
                "element_type": "minecraft:single_pool_element", "location": "test:plain",
                "processors": {"processors": []}, "projection": projection}}]})
            .to_string()
        };
        let pools = Pools::new(
            [
                ("test:start".into(), pool(start)),
                ("test:chain".into(), pool(house)),
                (
                    "minecraft:empty".into(),
                    json!({"fallback": "minecraft:empty", "elements": []}).to_string(),
                ),
            ]
            .into(),
        );
        layout_within(Draws::Vanilla, vertical, 1, &pools, &[])
            .unwrap()
            .len()
    };
    assert_eq!(pieces("terrain_matching", "rigid", 0), 2);
    assert_eq!(pieces("rigid", "rigid", 0), 1);
    set_blocked_skipped(true);
    assert_eq!(pieces("terrain_matching", "rigid", 0), 1);
    assert_eq!(pieces("terrain_matching", "terrain_matching", 0), 2);
    assert_eq!(pieces("terrain_matching", "rigid", 4064), 2);
}
