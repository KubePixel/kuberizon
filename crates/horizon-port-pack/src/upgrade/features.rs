//! Configured and placed features.
use super::{
    Report, kind,
    noise::noise,
    states, vanilla,
    vanilla_patches::{self, spread},
};
use serde_json::{Map, Value, json};

/// Feature types 26.3 dropped for compositions of other features; a pack
/// using them needs vanilla's composition, which the upgrade does not
/// write.
const REPLACED_FEATURES: [&str; 9] = [
    "basalt_pillar",
    "coral_mushroom",
    "desert_well",
    "glowstone_blob",
    "kelp",
    "sea_pickle",
    "seagrass",
    "twisting_vines",
    "weeping_vines",
];

/// 1.21.1's patch features (`RandomPatchConfiguration`): `flower` and
/// `no_bonemeal_flower` place exactly like `random_patch`.
const PATCHES: [&str; 3] = ["random_patch", "flower", "no_bonemeal_flower"];

/// A patch in 26.3's form, as vanilla's own patches were rewritten: its
/// placed feature tried `tries` times at a trapezoid offset of the spreads
/// (`nextInt(s + 1) - nextInt(s + 1)`), inside a one-entry selector so the
/// configured feature stays one file.
fn patch(config: &Value, report: &mut Report) -> Value {
    let int = |k: &str, d: i64| config.get(k).and_then(Value::as_i64).unwrap_or(d);
    let (tries, xz, y) = (int("tries", 128), int("xz_spread", 7), int("y_spread", 3));
    let mut placement = vec![
        json!({"type": "minecraft:count", "count": tries}),
        json!({"type": "minecraft:offset", "x": spread(xz), "y": spread(y), "z": spread(xz)}),
    ];
    let inner = config.get("feature").cloned().unwrap_or_default();
    let feature = if inner.is_object() {
        let p = placed(&inner, report);
        placement.extend(p["placement"].as_array().into_iter().flatten().cloned());
        p["feature"].clone()
    } else {
        json!({"type": "minecraft:simple_random_selector", "features": [inner]})
    };
    json!({"type": "minecraft:simple_random_selector",
        "features": [{"feature": feature, "placement": placement}]})
}

/// 1.21.1's `nether_forest_vegetation` as 26.3 wrote vanilla's crimson and
/// warped forest vegetation: on nylium, its block tried `spread_width²` times
/// at `nextInt(w) - nextInt(w)` (y from `spread_height`) where there is air.
fn nether_forest_vegetation(config: &Value, report: &mut Report) -> Value {
    let int = |k: &str| config.get(k).and_then(Value::as_i64).unwrap_or(1).max(1);
    let (w, h) = (int("spread_width"), int("spread_height"));
    let on = |tag: &str| {
        json!({"type": "minecraft:block_predicate_filter",
        "predicate": {"type": "minecraft:matching_block_tag", "tag": tag}})
    };
    let mut nylium = on("minecraft:nylium");
    nylium["predicate"]["offset"] = json!([0, -1, 0]);
    let block = feature(
        &json!({"type": "minecraft:simple_block",
            "config": {"to_place": config.get("state_provider").cloned().unwrap_or_default()}}),
        report,
    );
    json!({"type": "minecraft:simple_random_selector", "features": [{"feature": block,
        "placement": [nylium, {"type": "minecraft:count", "count": w * w},
            {"type": "minecraft:offset", "x": spread(w - 1), "y": spread(h - 1), "z": spread(w - 1)},
            on("minecraft:air")]}]})
}

/// 26.2's `basalt_columns` as 26.3 wrote vanilla's: nine times in ten a wide cluster of 50
/// columns, else a tight one of 15 (`ColumnFeature`), on what basalt may stand on.
fn basalt_columns(config: &Value) -> Value {
    let cluster = |reach: i32, columns: i32, weight: i32| {
        json!({"weight": weight, "data": {"placement": [], "feature": {
            "type": "minecraft:stepped_column_cluster",
            "block": {"id": "minecraft:basalt", "properties": {"axis": "y"}},
            "can_replace": {"type": "minecraft:any_of", "predicates": [
                {"type": "minecraft:matching_block_tag", "tag": "minecraft:air"},
                {"type": "minecraft:all_of", "predicates": [
                    {"type": "minecraft:matching_blocks", "blocks": "minecraft:lava"},
                    {"type": "minecraft:height_range", "min_inclusive": {"above_bottom": 0},
                        "max_inclusive": {"relative_to_sea_level": 0}}]}]},
            "cannot_place_on": "#minecraft:cannot_place_basalt_pillar_on",
            "continue_through": {"type": "minecraft:matching_blocks", "blocks": "minecraft:basalt"},
            "cluster_reach": reach, "column_count": columns,
            "column_reach": config["reach"], "height": config["height"]}}})
    };
    json!({"type": "minecraft:weighted_random_selector",
        "features": [cluster(5, 50, 9), cluster(8, 15, 1)]})
}

/// 26.2 block state provider types and their 26.3 names.
fn provider(t: &str) -> Option<&'static str> {
    Some(match t {
        "simple_state_provider" => "simple_state_provider",
        "weighted_state_provider" => "weighted",
        "rotated_block_provider" => "rotated",
        "randomized_int_state_provider" => "randomized_int",
        "rule_based_state_provider" => "rule_based",
        "noise_provider" => "noise",
        "dual_noise_provider" => "dual_noise",
        "noise_threshold_provider" => "noise_threshold",
        _ => return None,
    })
}

/// One placement modifier: `random_offset` became `offset` with one
/// provider per axis (x and z both from `xz_spread`, drawn in that order).
fn placement(m: &mut Value) {
    if kind(m) == Some("random_offset") {
        let xz = m.get("xz_spread").cloned().unwrap_or(json!(0));
        let y = m.get("y_spread").cloned().unwrap_or(json!(0));
        *m = json!({"type": "minecraft:offset", "x": xz.clone(), "y": y, "z": xz});
    }
}

/// `TrunkPlacer.setDirtAt` in 1.21.1 becomes `placeBelowTrunkBlock` with an
/// optional provider in 26.3. Use the target version's protected soil tag.
fn tree_soil(tree: &mut Value) {
    let Value::Object(config) = tree else {
        return;
    };
    let Some(dirt_provider) = config.remove("dirt_provider") else {
        return;
    };
    let force_dirt = config.remove("force_dirt") == Some(Value::Bool(true));
    config.entry("below_trunk_provider").or_insert_with(|| {
        if force_dirt {
            dirt_provider
        } else if dirt_provider == json!({"id": "minecraft:dirt"})
            || dirt_provider == json!({"id": "minecraft:dirt", "properties": {}})
        {
            vanilla("soil_beneath_tree")
        } else {
            json!({
                "type": "minecraft:rule_based",
                "rules": [{
                    "if_true": {"type": "minecraft:not", "predicate": {
                        "type": "minecraft:matching_block_tag",
                        "tag": "minecraft:cannot_replace_below_tree_trunk"
                    }},
                    "then": dirt_provider
                }]
            })
        }
    });
}

/// A configured feature in 26.3's form: `config` unwrapped, block state
/// providers renamed, nested features and placements upgraded.
pub(crate) fn feature(v: &Value, report: &mut Report) -> Value {
    let Value::Object(o) = v else {
        return v.clone();
    };
    let Some(t) = kind(v) else {
        return v.clone();
    };
    if PATCHES.contains(&t) {
        return patch(o.get("config").unwrap_or(&Value::Null), report);
    }
    if t == "nether_forest_vegetation" {
        return nether_forest_vegetation(o.get("config").unwrap_or(&Value::Null), report);
    }
    if t == "basalt_columns" {
        return basalt_columns(o.get("config").unwrap_or(&Value::Null));
    }
    if REPLACED_FEATURES.contains(&t) {
        report.unknown(format!("feature {t} (written as data in 26.3)"));
    }
    let mut n = Map::new();
    n.insert("type".into(), o["type"].clone());
    if let Some(Value::Object(config)) = o.get("config") {
        for (k, x) in config {
            n.insert(k.clone(), x.clone());
        }
    }
    if t == "forest_rock" {
        n.insert("type".into(), vanilla("block_blob"));
        n.insert(
            "can_place_on".into(),
            json!({"type": "minecraft:matching_block_tag",
                "tag": "minecraft:forest_rock_can_place_on"}),
        );
    }
    // A disk's provider was the rule based one alone, so it named no type.
    if t == "disk"
        && let Some(Value::Object(provider)) = n.get_mut("state_provider")
        && provider.contains_key("fallback")
        && !provider.contains_key("type")
    {
        provider.insert("type".into(), vanilla("rule_based_state_provider"));
    }
    let mut v = Value::Object(n);
    states(&mut v);
    nested(&mut v, report);
    if t == "tree" {
        tree_soil(&mut v);
    }
    crate::lithostitched::weighted_selector(&mut v);
    v
}

/// The block state provider an enchantment effect holds.
pub(crate) fn state_provider(v: &mut Value) {
    states(v);
    nested(v, &mut Report::default());
}

/// Inside a feature: block state providers, placed features and
/// configured features held inline.
fn nested(v: &mut Value, report: &mut Report) {
    match v {
        // The noise of a noise provider, inline.
        Value::Object(o) if o.contains_key("firstOctave") && o.contains_key("amplitudes") => {
            *v = noise(v, report);
        }
        Value::Object(o) => {
            if let Some(t) = kind(&Value::Object(o.clone()))
                && let Some(to) = provider(t)
            {
                if t == "simple_state_provider" {
                    // A direct provider is a state object: a bare string
                    // would name a provider in its registry instead.
                    *v = match o.get("state").cloned().unwrap_or_default() {
                        id @ Value::String(_) => json!({"id": id}),
                        state => state,
                    };
                    return;
                }
                o.insert("type".into(), vanilla(to));
            }
            // An inline placed feature: {feature, placement}.
            if o.contains_key("placement") && o.contains_key("feature") {
                let placed = placed(&Value::Object(o.clone()), report);
                *v = placed;
                return;
            }
            for x in o.values_mut() {
                if x.get("config").is_some() && x.get("type").is_some() {
                    *x = feature(x, report);
                } else {
                    nested(x, report);
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| nested(x, report)),
        _ => {}
    }
}

/// A placed feature: its feature (an id or inline) and its placement
/// modifiers.
pub(crate) fn placed(v: &Value, report: &mut Report) -> Value {
    let mut v = v.clone();
    states(&mut v);
    if let Some(f) = v.get("feature").cloned()
        && f.is_object()
    {
        v["feature"] = feature(&f, report);
    }
    if let Some(Value::Array(ms)) = v.get_mut("placement") {
        for m in ms.iter_mut() {
            placement(m);
        }
        // A 26.3 file already has the patch's own offset.
        let split = ms.iter().any(|m| kind(m) == Some("offset"));
        if let Some(id) = v["feature"].as_str()
            && !split
            && !report
                .own_patches
                .contains(id.strip_prefix("minecraft:").unwrap_or(id))
            && let Some((feature, tries)) = vanilla_patches::split(id)
        {
            v["feature"] = Value::String(feature);
            if let Some(Value::Array(ms)) = v.get_mut("placement") {
                ms.extend(tries);
            }
        }
    }
    v
}
