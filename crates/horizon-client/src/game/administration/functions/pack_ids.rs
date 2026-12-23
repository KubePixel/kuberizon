//! The data packs' and mods' own registry entries in the commands' registries, as Java binds
//! every registry and tag before `ServerFunctionLibrary` compiles a function.
use super::{DataStore, Game};
use horizon_client::command::args::Registries;
use std::collections::{BTreeMap, HashSet};

/// Ids and tags (true) added to a registry, to take back at the next load.
pub(super) type AddedIds = BTreeMap<(String, bool), Vec<String>>;

/// The registries whose live lists other code keeps: the dialogs' order is the clients'
/// (`sync_dialog_ids`), the rest are listed from the world's tables.
const KEPT_ELSEWHERE: [(&str, bool); 10] = [
    ("minecraft:dialog", false),
    ("minecraft:item", true),
    ("minecraft:block", true),
    ("minecraft:enchantment", false),
    ("minecraft:predicate", false),
    ("minecraft:item_modifier", false),
    ("minecraft:slot_source", false),
    ("minecraft:slot_source", true),
    ("minecraft:loot_table", false),
    ("minecraft:advancement", false),
];

/// Adds the entries and tags that `names` (`DataStore::files` keys: `damage_type/a:b`,
/// `tags/a:worldgen/biome/b`) give the registries the game exported, except those of `skip`.
/// shortcut: a file's load conditions are not read, so a line naming an entry they drop still
/// loads and fails when it runs; read them here when a pack needs the difference.
pub(super) fn add_data_ids<'a>(
    registries: &mut Registries,
    names: impl Iterator<Item = &'a String>,
    skip: &[(&str, bool)],
) -> AddedIds {
    let mut found = AddedIds::new();
    for name in names {
        let Some((kind, id)) = name
            .split_once(':')
            .and_then(|(head, path)| Some((head.rsplit_once('/')?, path)))
            .map(|((kind, ns), path)| (kind, (ns, path)))
        else {
            continue;
        };
        let (ns, path) = id;
        let (registry, path, tag) = if kind == "tags" {
            // `worldgen/biome` is one registry's folder.
            let depth = if path.starts_with("worldgen/") { 1 } else { 0 };
            let Some((at, _)) = path.match_indices('/').nth(depth) else {
                continue;
            };
            (&path[..at], &path[at + 1..], true)
        } else {
            (kind, path, false)
        };
        found
            .entry((format!("minecraft:{registry}"), tag))
            .or_default()
            .push(format!("{ns}:{path}"));
    }
    found.retain(|(registry, tag), ids| {
        if skip.contains(&(registry.as_str(), *tag)) {
            return false;
        }
        let Some(entry) = registries.by_registry.get_mut(registry) else {
            return false;
        };
        let list = if *tag {
            &mut entry.tags
        } else {
            &mut entry.ids
        };
        let known: HashSet<&String> = list.iter().collect();
        ids.sort();
        ids.dedup();
        ids.retain(|id| !known.contains(id));
        list.extend_from_slice(ids);
        list.sort();
        !ids.is_empty()
    });
    found
}

impl Game<'_> {
    /// [`add_data_ids`] for the live registries, without what the last load added.
    pub(super) fn sync_data_ids(&mut self, store: &DataStore) {
        let registries = &mut self.ui.registries;
        for ((registry, tag), ids) in std::mem::take(&mut self.fns.added_ids) {
            if let Some(entry) = registries.by_registry.get_mut(&registry) {
                let list = if tag { &mut entry.tags } else { &mut entry.ids };
                list.retain(|id| ids.binary_search(id).is_err());
            }
        }
        self.fns.added_ids = add_data_ids(registries, store.registry_names(), &KEPT_ELSEWHERE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packs_files_join_the_registries_they_belong_to() {
        let mut registries = Registries::from_export(&serde_json::json!({"by_registry": {
            "minecraft:damage_type": {"ids": ["minecraft:fall"], "tags": []},
            "minecraft:dialog": {"ids": ["minecraft:quick"], "tags": []},
            "minecraft:enchantment": {"ids": [], "tags": ["minecraft:curse"]},
            "minecraft:worldgen/biome": {"ids": ["minecraft:plains"], "tags": []},
        }}));
        let names = [
            "damage_type/a:deep/burn",
            "damage_type/minecraft:fall",
            "dialog/a:menu",
            "tags/a:enchantment/set/one",
            "tags/a:worldgen/biome/cold",
            "worldgen/biome/a:moor",
            "recipe/a:unknown_registry",
        ]
        .map(str::to_owned);
        let added = add_data_ids(
            &mut registries,
            names.iter(),
            &[("minecraft:dialog", false)],
        );
        assert_eq!(
            registries.ids("minecraft:damage_type"),
            ["a:deep/burn", "minecraft:fall"]
        );
        assert_eq!(registries.ids("minecraft:dialog"), ["minecraft:quick"]);
        assert_eq!(
            registries.tags("minecraft:enchantment"),
            ["a:set/one", "minecraft:curse"]
        );
        assert_eq!(registries.tags("minecraft:worldgen/biome"), ["a:cold"]);
        assert_eq!(
            registries.ids("minecraft:worldgen/biome"),
            ["a:moor", "minecraft:plains"]
        );
        assert_eq!(
            added[&("minecraft:damage_type".to_owned(), false)],
            ["a:deep/burn"],
            "what was there before is not taken back"
        );
    }
}
