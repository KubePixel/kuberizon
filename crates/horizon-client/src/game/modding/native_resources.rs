//! Resource reads for native mods through the game's selected pack stacks.
use super::Game;
use horizon_assets::resource_source::{ResourceSource, read_winning_resource};
use mod_api::{Identifier, PackSource, PackType};

impl Game<'_> {
    /// The winning bytes of `identifier` in `pack_type`'s stack. Client
    /// resources are already resolved into `PackResources::source` by
    /// `packs::resources` (filters and overrides included); server data is
    /// resolved here in vanilla's priority order: the selected world packs
    /// (later overrides earlier), then the mods' content root, then the game's
    /// own data unless `minecraft:vanilla` is disabled.
    pub(in crate::game) fn resource(
        &self,
        pack_type: PackType,
        identifier: &Identifier,
    ) -> Option<Vec<u8>> {
        let (top, sources) = if pack_type == PackType::ClientResources {
            // A server has no client resource stack to read; only a client
            // selects the asset packs this asks about.
            if !self.options.execution_role.is_client() {
                return None;
            }
            ("assets", vec![&self.pack.source])
        } else {
            let mut sources = Vec::new();
            if !self.cmds.vanilla_disabled {
                sources.push(&self.pack.data_source);
            }
            sources.push(&self.pack.data_changes);
            if self.options.execution_role.is_logical_server() {
                sources.extend(self.fns.pack_sources().rev());
            }
            ("data", sources)
        };
        let name = format!("{top}/{}/{}", identifier.namespace(), identifier.path());
        read_winning_resource(&sources, &name, mod_api::MAX_RESOURCE_BYTES)
    }

    /// The pack the winning file of `identifier` comes from, in `resource`'s order. Server
    /// data: world packs, then the mods' content, then the game's own data. Client resources:
    /// the selected and server packs from the top, then the mods' assets over the game's own.
    pub(in crate::game) fn resource_pack(
        &self,
        pack_type: PackType,
        identifier: &Identifier,
    ) -> Option<(String, PackSource)> {
        match pack_type {
            PackType::ServerData => self.data_pack_of(identifier),
            PackType::ClientResources => self.asset_pack_of(identifier),
            _ => None,
        }
    }

    /// Every pack's copy of `identifier`, lowest first, in the order `resource` picks from.
    pub(in crate::game) fn resource_stack(
        &self,
        pack_type: PackType,
        identifier: &Identifier,
    ) -> Vec<(String, Vec<u8>)> {
        let file = format!("{}/{}", identifier.namespace(), identifier.path());
        if pack_type == PackType::ClientResources {
            if !self.options.execution_role.is_client() {
                return Vec::new();
            }
            let name = format!("assets/{file}");
            return self.pack.source.copies(&name, mod_api::MAX_RESOURCE_BYTES);
        }
        let name = format!("data/{file}");
        let read =
            |source: &ResourceSource| source.read_limited(&name, mod_api::MAX_RESOURCE_BYTES).ok();
        let mut copies = Vec::new();
        if !self.cmds.vanilla_disabled {
            copies.extend(read(&self.pack.data_source).map(|bytes| ("vanilla".to_owned(), bytes)));
        }
        copies.extend(read(&self.pack.data_changes).map(|bytes| ("mods".to_owned(), bytes)));
        if self.options.execution_role.is_logical_server() {
            for pack in self.fns.enabled_world_packs().rev() {
                if pack.filter().is_some_and(|filter| filter.hides_file(&name)) {
                    copies.clear();
                }
                copies.extend(read(pack.source()).map(|bytes| (pack.id.clone(), bytes)));
            }
        }
        copies
    }

    /// The files under `folder` of `namespace`, as `resource` finds them.
    pub(in crate::game) fn resource_list(
        &self,
        pack_type: PackType,
        namespace: &str,
        folder: &str,
    ) -> Vec<Identifier> {
        let client = pack_type == PackType::ClientResources;
        // A namespace of more than one part would list another's files.
        if namespace.is_empty()
            || namespace.contains('/')
            || client && !self.options.execution_role.is_client()
        {
            return Vec::new();
        }
        let top = format!("{}/{namespace}/", if client { "assets" } else { "data" });
        let prefix = match folder {
            "" => top.clone(),
            folder => format!("{top}{folder}/"),
        };
        let mut names = std::collections::BTreeSet::new();
        if client {
            names.extend(self.pack.source.list(&prefix));
        } else {
            if !self.cmds.vanilla_disabled {
                names.extend(self.pack.data_source.list(&prefix));
            }
            names.extend(self.pack.data_changes.list(&prefix));
            if self.options.execution_role.is_logical_server() {
                for pack in self.fns.enabled_world_packs().rev() {
                    if let Some(filter) = pack.filter() {
                        names.retain(|name| !filter.hides_file(name));
                    }
                    names.extend(pack.source().list(&prefix));
                }
            }
        }
        let id = |name: &String| {
            Identifier::parse(&format!("{namespace}:{}", name.strip_prefix(&top)?)).ok()
        };
        names.iter().filter_map(id).collect()
    }

    fn data_pack_of(&self, identifier: &Identifier) -> Option<(String, PackSource)> {
        let name = format!("data/{}/{}", identifier.namespace(), identifier.path());
        if self.options.execution_role.is_logical_server()
            && let Some(pack) = self
                .fns
                .enabled_world_packs()
                .find(|pack| pack.source().contains(&name))
        {
            let source = pack.selection.as_ref().map(|info| info.source);
            return Some((
                pack.id.clone(),
                source.map_or(PackSource::World, pack_source),
            ));
        }
        if self.pack.data_changes.contains(&name) {
            return Some(("mods".to_owned(), PackSource::BuiltIn));
        }
        (!self.cmds.vanilla_disabled && self.pack.data_source.contains(&name))
            .then(|| ("vanilla".to_owned(), PackSource::BuiltIn))
    }

    /// The pack stack is found again as the last reload built it (`startup_root`); the
    /// resolved source says whether the asset survived the packs' filters at all.
    fn asset_pack_of(&self, identifier: &Identifier) -> Option<(String, PackSource)> {
        if !self.options.execution_role.is_client() {
            return None;
        }
        let name = format!("assets/{}/{}", identifier.namespace(), identifier.path());
        if !self.pack.source.contains(&name) {
            return None;
        }
        let vanilla = self.vanilla_root();
        let server = &self.server_packs.active;
        let enabled = super::packs::enabled_packs(
            &vanilla,
            &self.settings.resource_packs,
            server,
            &self.mods,
        );
        let downloaded = enabled.len() - server.len();
        for (i, pack) in enabled.iter().enumerate().rev() {
            let Ok(source) = pack.source.open() else {
                continue;
            };
            let overlays = pack
                .overlays
                .iter()
                .filter_map(|dir| source.subdirectory(dir).ok());
            if std::iter::once(source.clone())
                .chain(overlays)
                .any(|layer| layer.contains(&name))
            {
                let from = super::packs::source_of(pack, i >= downloaded);
                return Some((pack.id.clone(), pack_source(from)));
            }
        }
        // Below the packs: the game's own file unless a mod's layer replaced it.
        let id = if self.pack.source.folder_of(&name).as_deref() == Some(vanilla.as_path()) {
            "vanilla"
        } else {
            "mods"
        };
        Some((id.to_owned(), PackSource::BuiltIn))
    }
}

pub(super) fn pack_source(source: horizon_client::pack_screen::Source) -> PackSource {
    use horizon_client::pack_screen::Source;
    match source {
        Source::Feature => PackSource::Feature,
        Source::BuiltIn => PackSource::BuiltIn,
        Source::Default => PackSource::Default,
        Source::Server => PackSource::Server,
        Source::World => PackSource::World,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(value: &str) -> Identifier {
        Identifier::parse(value).unwrap()
    }

    #[test]
    #[ignore = "daily"]
    fn server_resource_uses_the_higher_of_two_selected_world_packs() {
        super::super::native_entity_refs::tests::with_game(|game| {
            let scratch = tempfile::tempdir().unwrap();
            game.world_root = scratch.path().to_owned();
            for (name, bytes) in [("low", "low"), ("high", "high")] {
                let pack = game.world_root.join("datapacks").join(name);
                std::fs::create_dir_all(pack.join("data/demo/value")).unwrap();
                std::fs::write(
                    pack.join("pack.mcmeta"),
                    r#"{"pack":{"description":"test","pack_format":121,"min_format":[121,0],"max_format":[121,0]}}"#,
                )
                .unwrap();
                std::fs::write(pack.join("data/demo/value/order.json"), bytes).unwrap();
            }
            game.build_registries();
            game.set_allow_commands(true);
            assert!(game.run_command("reload"));
            assert!(game.run_command("datapack disable \"file/high\""));
            assert!(game.run_command("datapack disable \"file/low\""));
            assert!(game.run_command("datapack enable \"file/low\" first"));
            assert!(game.run_command("datapack enable \"file/high\" last"));
            assert_eq!(
                game.resource(PackType::ServerData, &id("demo:value/order.json"))
                    .as_deref(),
                Some(b"high".as_slice())
            );
            let copy = |pack: &str, bytes: &str| (pack.to_owned(), bytes.as_bytes().to_vec());
            assert_eq!(
                game.resource_stack(PackType::ServerData, &id("demo:value/order.json")),
                [copy("file/low", "low"), copy("file/high", "high")]
            );
            // Each file once, the folders inside too; a folder's name is no prefix.
            let list = |space, folder| game.resource_list(PackType::ServerData, space, folder);
            assert_eq!(list("demo", "value"), [id("demo:value/order.json")]);
            assert_eq!(list("demo", ""), [id("demo:value/order.json")]);
            assert!(list("demo", "val").is_empty());
            assert!(list("demo", "value/order.json").is_empty());
            assert!(
                list("minecraft", "enchantment")
                    .contains(&id("minecraft:enchantment/sharpness.json"))
            );
            assert!(list("", "").is_empty() && list("demo/value", "").is_empty());
            assert!(game.run_command("datapack disable \"file/low\""));
            assert!(game.run_command("datapack enable \"file/low\" last"));
            assert_eq!(
                game.resource(PackType::ServerData, &id("demo:value/order.json"))
                    .as_deref(),
                Some(b"low".as_slice())
            );
        });
    }

    #[test]
    #[ignore = "daily"]
    fn resource_pack_names_the_pack_the_winning_file_comes_from() {
        use horizon_assets::resource_source::{Resource, ResourceSource};
        use std::collections::BTreeMap;
        super::super::native_entity_refs::tests::with_game(|game| {
            let scratch = tempfile::tempdir().unwrap();
            game.world_root = scratch.path().to_owned();
            let pack = game.world_root.join("datapacks").join("mine");
            std::fs::create_dir_all(pack.join("data/minecraft/enchantment")).unwrap();
            std::fs::write(
                pack.join("pack.mcmeta"),
                r#"{"pack":{"description":"test","pack_format":121,"min_format":[121,0],"max_format":[121,0]}}"#,
            )
            .unwrap();
            std::fs::write(pack.join("data/minecraft/enchantment/sharpness.json"), "{}").unwrap();
            game.build_registries();
            game.set_allow_commands(true);
            assert!(game.run_command("reload"));
            game.pack.data_changes = ResourceSource::indexed(BTreeMap::from([(
                "data/demo/machines/furnace.json".to_owned(),
                Resource::bytes(b"{}".to_vec()),
            )]));
            let pack_of = |game: &crate::game::Game<'_>, value| {
                game.resource_pack(PackType::ServerData, &id(value))
            };
            assert_eq!(
                pack_of(game, "minecraft:enchantment/smite.json"),
                Some(("vanilla".to_owned(), PackSource::BuiltIn))
            );
            assert_eq!(
                pack_of(game, "demo:machines/furnace.json"),
                Some(("mods".to_owned(), PackSource::BuiltIn))
            );
            assert_eq!(
                pack_of(game, "minecraft:enchantment/sharpness.json"),
                Some(("file/mine".to_owned(), PackSource::World))
            );
            assert!(game.run_command("datapack disable \"file/mine\""));
            assert_eq!(
                pack_of(game, "minecraft:enchantment/sharpness.json"),
                Some(("vanilla".to_owned(), PackSource::BuiltIn))
            );
            assert_eq!(pack_of(game, "minecraft:enchantment/not_real.json"), None);
        });
    }

    #[test]
    #[ignore = "daily"]
    fn client_resource_pack_names_the_pack_over_vanilla() {
        use horizon_client::packs;
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let scratch = tempfile::tempdir().unwrap();
            let pack = scratch.path().join("override");
            std::fs::create_dir_all(pack.join("assets/minecraft/models/block")).unwrap();
            std::fs::write(
                pack.join("pack.mcmeta"),
                br#"{"pack":{"description":"test","pack_format":97}}"#,
            )
            .unwrap();
            std::fs::write(pack.join("assets/minecraft/models/block/stone.json"), "{}").unwrap();
            let own = game
                .pack
                .source
                .read("assets/minecraft/models/block/stone.json");
            let server = packs::folder(scratch.path(), packs::RESOURCE_FORMAT);
            game.pack.source = packs::resources(game.pack.source.clone(), &server).unwrap();
            game.server_packs.active = server;
            let pack_of = |game: &crate::game::Game<'_>, value| {
                game.resource_pack(PackType::ClientResources, &id(value))
            };
            assert_eq!(
                pack_of(game, "minecraft:models/block/stone.json"),
                Some(("file/override".to_owned(), PackSource::Server))
            );
            assert_eq!(
                pack_of(game, "minecraft:models/block/dirt.json"),
                Some(("vanilla".to_owned(), PackSource::BuiltIn))
            );
            assert_eq!(pack_of(game, "minecraft:models/block/not_real.json"), None);
            let stack = |value| game.resource_stack(PackType::ClientResources, &id(value));
            assert_eq!(
                stack("minecraft:models/block/stone.json"),
                [
                    ("vanilla".to_owned(), own.unwrap()),
                    ("file/override".to_owned(), b"{}".to_vec())
                ]
            );
            assert_eq!(stack("minecraft:models/block/dirt.json").len(), 1);
            let blocks = game.resource_list(PackType::ClientResources, "minecraft", "models/block");
            let count = |value| blocks.iter().filter(|b| **b == id(value)).count();
            assert_eq!(count("minecraft:models/block/stone.json"), 1);
            assert_eq!(count("minecraft:models/block/dirt.json"), 1);
            assert!(stack("minecraft:models/block/not_real.json").is_empty());
        });
    }

    #[test]
    #[ignore = "daily"]
    fn server_data_reads_vanilla_files_and_refuses_missing_ones() {
        super::super::native_entity_refs::tests::with_game(|game| {
            let bytes = game
                .resource(
                    PackType::ServerData,
                    &id("minecraft:enchantment/sharpness.json"),
                )
                .expect("the game's own data pack holds sharpness");
            assert!(bytes.starts_with(b"{"));
            assert!(
                game.resource(
                    PackType::ServerData,
                    &id("minecraft:enchantment/not_a_real_enchantment.json")
                )
                .is_none()
            );
            // A server has no selected client asset stack to read.
            assert!(
                game.resource(
                    PackType::ClientResources,
                    &id("minecraft:models/block/stone.json")
                )
                .is_none()
            );
        });
    }

    #[test]
    #[ignore = "daily"]
    fn server_data_reads_mod_content_and_lets_it_override_the_game() {
        use horizon_assets::resource_source::{Resource, ResourceSource};
        use std::collections::BTreeMap;
        super::super::native_entity_refs::tests::with_game(|game| {
            let vanilla = game
                .resource(
                    PackType::ServerData,
                    &id("minecraft:enchantment/sharpness.json"),
                )
                .expect("the game's own data pack holds sharpness");
            game.pack.data_changes = ResourceSource::indexed(BTreeMap::from([
                (
                    "data/demo/machines/furnace.json".to_owned(),
                    Resource::bytes(b"{\"mod\":true}".to_vec()),
                ),
                (
                    "data/minecraft/enchantment/sharpness.json".to_owned(),
                    Resource::bytes(b"{\"pack\":true}".to_vec()),
                ),
            ]));
            // A mod's own data file resolves through its content layer.
            assert_eq!(
                game.resource(PackType::ServerData, &id("demo:machines/furnace.json"))
                    .as_deref(),
                Some(&b"{\"mod\":true}"[..])
            );
            // A later layer in the stack overrides the game's own data.
            assert_eq!(
                game.resource(
                    PackType::ServerData,
                    &id("minecraft:enchantment/sharpness.json")
                )
                .as_deref(),
                Some(&b"{\"pack\":true}"[..])
            );
            assert_ne!(vanilla, b"{\"pack\":true}");
        });
    }

    #[test]
    #[ignore = "daily"]
    fn client_assets_read_the_winning_pack_file() {
        super::super::native_entity_refs::tests::with_client_game(|game| {
            let bytes = game
                .resource(
                    PackType::ClientResources,
                    &id("minecraft:models/block/stone.json"),
                )
                .expect("the vanilla asset pack holds stone's model");
            assert!(bytes.starts_with(b"{"));
            assert!(
                game.resource(
                    PackType::ClientResources,
                    &id("minecraft:models/block/not_a_real_model.json")
                )
                .is_none()
            );
        });
    }
}
