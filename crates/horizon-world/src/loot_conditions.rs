use super::*;
/// A kind's overlay files over what the resource root provided: the top
/// pack's file for each id replaces the rest (`SimpleJsonResourceReloadListener`
/// sees one resource per id).
pub(super) fn overlay_map(overlay: &PackOverlay, kind: &str, out: &mut HashMap<String, Value>) {
    overlay_map_where(overlay, kind, out, |_| true);
}

/// [`overlay_map`] keeping only the files `wanted` takes, before their load conditions are asked:
/// a reader that uses some of a kind's files leaves the rest's conditions to their own load,
/// which knows what they may ask (a recipe's `neoforge:tag_empty` needs the load's item tags).
pub(super) fn overlay_map_where(
    overlay: &PackOverlay,
    kind: &str,
    out: &mut HashMap<String, Value>,
    wanted: impl Fn(&Value) -> bool,
) {
    for (id, files) in overlay.kind(kind) {
        let Ok(v) = serde_json::from_slice::<Value>(PackOverlay::top(files)) else {
            continue;
        };
        out.insert(id.to_owned(), v);
    }
    if matches!(
        kind,
        "loot_table" | "item_modifier" | "predicate" | "enchantment"
    ) {
        out.values_mut()
            .for_each(crate::default_namespace::complete_loot);
    }
    out.retain(|id, value| wanted(value) && overlay.conditions.allows_id(value, kind, id));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_log;
    use serde_json::json;

    /// Loot reads only smelting recipes: another recipe whose conditions ask about item tags is
    /// left to the recipe load, not refused here as unknown.
    #[test]
    fn only_wanted_files_have_their_conditions_asked() {
        test_log::capture();
        test_log::clear();
        let file = |v: Value| vec![serde_json::to_vec(&v).unwrap()];
        let files = [
            (
                "recipe/powah:energizing/uraninite".to_owned(),
                file(json!({"type": "powah:energizing", "neoforge:conditions": [
                    {"type": "neoforge:not", "value": {"type": "neoforge:tag_empty", "tag": "c:ingots/uranium"}}]})),
            ),
            (
                "recipe/gem:ruby_smelting".to_owned(),
                file(
                    json!({"type": "minecraft:smelting", "neoforge:conditions": [
                    {"type": "neoforge:mod_loaded", "modid": "gem"}]}),
                ),
            ),
            (
                "recipe/other:smelting".to_owned(),
                file(
                    json!({"type": "minecraft:smelting", "neoforge:conditions": [
                    {"type": "neoforge:mod_loaded", "modid": "absent"}]}),
                ),
            ),
        ];
        let conditions = crate::conditions::LoadConditions::new(["gem", "powah"]);
        let overlay = PackOverlay {
            conditions: &conditions,
            files: &files,
            hidden: &[],
        };
        let mut recipes = HashMap::new();
        overlay_map_where(&overlay, "recipe", &mut recipes, |r| {
            r["type"] == "minecraft:smelting"
        });
        assert_eq!(recipes.keys().collect::<Vec<_>>(), ["gem:ruby_smelting"]);
        test_log::with_records(|records| assert!(records.is_empty(), "{records:?}"));
    }
}
