use super::*;
use horizon_client::datapack::{DataStore, FunctionLine};
use horizon_client::text::Text;
use mod_api::{AddPackFindersEvent, Hooks, Identifier, ModEntry};
use mod_platform::testing::with_mods;
use std::{fs, io::Write, path::PathBuf};

const ASSET_PACK: &str = "assets/packmod/resourcepacks/optional";
const DATA_PACK: &str = "data/packmod/datapacks/optional";
const ASSET: &str = "assets/packmod/lang/en_us.json";

struct Fixture {
    root: PathBuf,
    package: PathBuf,
    archive: bool,
    files: Vec<(String, Vec<u8>)>,
}
impl Fixture {
    fn new(archive: bool) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let number = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "pack-finders-{}-{}-{number}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        fs::create_dir(&root).unwrap();
        let metadata = |format: (i64, i64)| {
            serde_json::to_vec(&serde_json::json!({
                "pack": {"description": {"translate": "packmod.description"},
                    "min_format": [format.0, format.1], "max_format": [format.0, format.1]},
                "filter": {"block": [{"namespace": "packmod", "path": "lang/hidden\\.json"}]},
            }))
            .unwrap()
        };
        let package = root.join(if archive { "packmod.hmod" } else { "packmod" });
        let fixture = Self {
            root, package, archive,
            files: vec![
                ("horizon-mod.toml".into(), b"id='packmod'\nname='Pack mod'\nversion='1'\napi='0.2'\ncapabilities=['registries']\n".to_vec()),
                (ASSET.into(), br#"{"packmod.optional.title":"Optional example","packmod.description":"An optional test pack"}"#.to_vec()),
                (format!("{ASSET_PACK}/pack.mcmeta"), metadata(horizon_core::version::RESOURCE_PACK_FORMAT)),
                (format!("{ASSET_PACK}/{ASSET}"), br#"{"packmod.optional":"first"}"#.to_vec()),
                (format!("{DATA_PACK}/pack.mcmeta"), metadata(horizon_core::version::DATA_PACK_FORMAT)),
                (format!("{DATA_PACK}/data/packmod/function/probe.mcfunction"), b"say from-optional\n".to_vec()),
            ],
        };
        fixture.publish();
        fixture
    }
    fn publish(&self) {
        if self.archive {
            let next = self.package.with_extension("next.hmod");
            let mut zip = zip::ZipWriter::new(fs::File::create(&next).unwrap());
            for (name, bytes) in &self.files {
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(bytes).unwrap();
            }
            zip.finish().unwrap();
            fs::rename(next, &self.package).unwrap();
        } else {
            for (name, bytes) in &self.files {
                let path = self.package.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, bytes).unwrap();
            }
        }
    }
    fn sources(&self) -> ModsState {
        ModsState {
            selected: vec![horizon_mod_package::selection::SelectedPackage {
                path: self.package.clone(),
                package: horizon_mod_package::Package::read(&self.package).unwrap(),
            }]
            .into(),
            ..Default::default()
        }
    }
    fn asset_id(&self) -> String {
        format!("mod/packmod:{ASSET_PACK}")
    }
    fn data_id(&self) -> String {
        format!("mod/packmod:{DATA_PACK}")
    }
    fn replace_asset(&mut self) {
        self.files
            .iter_mut()
            .find(|(name, _)| name == &format!("{ASSET_PACK}/{ASSET}"))
            .unwrap()
            .1 = br#"{"packmod.optional":"second"}"#.to_vec();
        self.publish();
    }
    fn add_feature_flag(&mut self) {
        let file = self
            .files
            .iter_mut()
            .find(|(name, _)| name == &format!("{DATA_PACK}/pack.mcmeta"))
            .unwrap();
        let mut meta: serde_json::Value = serde_json::from_slice(&file.1).unwrap();
        meta["features"] = serde_json::json!({"enabled": ["minecraft:trade_rebalance"]});
        file.1 = serde_json::to_vec(&meta).unwrap();
        self.publish();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

struct Finder {
    feature: bool,
    required: bool,
    position: PackPosition,
    hidden: bool,
}
#[mod_api::__subscriptions]
impl Hooks for Finder {
    fn add_pack_finders(&self, _host: HostSide<'_>, event: &mut AddPackFindersEvent<'_>) {
        for (kind, path) in [
            (PackType::ClientResources, ASSET_PACK),
            (PackType::ServerData, DATA_PACK),
        ] {
            let mut pack = PackRegistration::new(
                Identifier::parse(&format!("packmod:{path}")).unwrap(),
                kind,
                mod_api::Text::translate("packmod.optional.title", vec![]),
            );
            pack.always_active = self.required;
            pack.position = self.position;
            pack.hidden = self.hidden;
            if self.feature && kind == PackType::ServerData {
                pack.source = PackSource::Feature;
            }
            event.packs.add_pack_finders(pack).unwrap();
        }
    }
}
fn with_finder(test: impl FnOnce()) {
    with_finder_config(false, false, test);
}
fn with_finder_config(feature: bool, required: bool, test: impl FnOnce()) {
    with_finder_hidden(feature, required, false, test);
}
fn with_finder_hidden(feature: bool, required: bool, hidden: bool, test: impl FnOnce()) {
    with_mods(
        vec![ModEntry::new(
            "packmod",
            Box::new(Finder {
                feature,
                required,
                position: PackPosition::Bottom,
                hidden,
            }),
        )]
        .into(),
        test,
    );
}

#[test]
fn hidden_packs_reach_the_screens_marked_hidden_and_still_apply() {
    let fixture = Fixture::new(false);
    let sources = fixture.sources();
    with_finder_hidden(false, true, true, || {
        let packs = discover(PackType::ClientResources, &sources);
        let infos = crate::game::packs::pack_infos(&fixture.root, &[], &packs);
        let info = infos
            .iter()
            .find(|info| info.id == fixture.asset_id())
            .unwrap();
        assert!(info.hidden && info.required);
        let data = data_packs(&sources);
        assert!(data[0].selection.as_ref().is_some_and(|info| info.hidden));
        // Required and hidden: on without the player picking it.
        let base = fixture.root.join("base");
        fs::create_dir_all(base.join("assets/packmod/lang")).unwrap();
        fs::write(base.join(ASSET), b"base").unwrap();
        let on = packs::resources(
            ResourceSource::directory(base),
            &packs::enabled(&packs, &[fixture.asset_id()]),
        )
        .unwrap();
        assert_eq!(on.read(ASSET).unwrap(), br#"{"packmod.optional":"first"}"#);
    });
}

/// Fabric's `PackActivationType.DEFAULT_ENABLED`.
struct StartsOn;
#[mod_api::__subscriptions]
impl Hooks for StartsOn {
    fn add_pack_finders(&self, _host: HostSide<'_>, event: &mut AddPackFindersEvent<'_>) {
        for (kind, path) in [
            (PackType::ClientResources, ASSET_PACK),
            (PackType::ServerData, DATA_PACK),
        ] {
            let mut pack = PackRegistration::new(
                Identifier::parse(&format!("packmod:{path}")).unwrap(),
                kind,
                mod_api::Text::literal("Starts on"),
            );
            pack.default_enabled = true;
            event.packs.add_pack_finders(pack).unwrap();
        }
    }
}

#[test]
fn a_default_enabled_pack_starts_on_once_and_stays_off_once_turned_off() {
    let fixture = Fixture::new(false);
    let sources = fixture.sources();
    let mods = vec![ModEntry::new("packmod", Box::new(StartsOn))].into();
    with_mods(mods, || {
        let found = discover(PackType::ClientResources, &sources);
        let on = |settings: &horizon_client::settings::Settings| {
            packs::enabled(&found, &settings.resource_packs)
                .iter()
                .any(|pack| pack.id == fixture.asset_id())
        };
        let file = fixture.root.join("options.txt");
        let mut settings = horizon_client::settings::Settings::default();
        settings.resource_packs = vec!["vanilla".into(), "file/mine.zip".into()];
        assert!(!on(&settings));
        crate::game::packs::select_default_packs(&mut settings, &found);
        assert_eq!(
            settings.resource_packs,
            [
                "vanilla".to_owned(),
                "file/mine.zip".into(),
                fixture.asset_id()
            ]
        );
        assert!(on(&settings));
        // The player turns it off; the next start leaves it off.
        settings
            .resource_packs
            .retain(|id| *id != fixture.asset_id());
        settings.save(&file);
        let mut next = horizon_client::settings::Settings::load(&file);
        crate::game::packs::select_default_packs(&mut next, &found);
        assert!(!on(&next));
        assert_eq!(next.resource_packs, ["vanilla", "file/mine.zip"]);

        // Its data pack: on in a new world's options and in an old world, until turned off.
        let data = data_packs(&sources);
        let id = data[0].id.clone();
        let mut options = crate::title::WorldOptions::default();
        options.set_additional_data_packs(data.clone().into());
        assert!(options.data_packs.contains(&id));
        options.data_packs.retain(|pack| *pack != id);
        options.set_additional_data_packs(data.clone().into());
        assert!(
            !options.data_packs.contains(&id),
            "turned off, then refreshed"
        );
        let world = fixture.root.join("world");
        fs::create_dir(&world).unwrap();
        let repository = data_repository(&world, &fixture.root, &data);
        let enabled = || horizon_client::datapack::enabled_ids(&world, &repository, &[]);
        assert!(enabled().contains(&id));
        let off = serde_json::json!({"enabled": ["vanilla"], "disabled": [id]});
        fs::write(world.join("datapacks.json"), off.to_string()).unwrap();
        assert!(!enabled().contains(&id));
    });
}

/// A mod leaves out, rewrites and adds files of a world's pack: what loads is its answer, for a
/// file it hid the copy of the pack below.
#[test]
fn a_mod_changes_the_files_of_a_worlds_data_pack() {
    struct Options;
    #[mod_api::__subscriptions]
    impl Hooks for Options {
        fn data_pack_file(
            &self,
            _: &mod_api::RegistrationContext,
            event: &mut mod_api::DataPackFileEvent<'_>,
        ) {
            if event.pack != "file/high" {
                return;
            }
            let path = |name: &str| format!("data/demo/function/{name}.mcfunction");
            event.hide = event.path == path("hidden");
            if event.path == path("changed") {
                assert_eq!(event.files.read("options.txt").unwrap(), b"new");
                *event.replace = Some(b"say replaced".to_vec());
            }
        }
        fn pack_added_files(
            &self,
            _: &mod_api::RegistrationContext,
            event: &mut mod_api::PackAddedFilesEvent<'_>,
        ) {
            assert_eq!(event.pack_type, PackType::ServerData);
            if event.pack == "file/high" {
                let functions = event.files.list("data/demo/function/");
                assert_eq!(functions.len(), 3);
                for name in ["added", "kept"] {
                    let path = format!("data/demo/function/{name}.mcfunction");
                    event.added.push((path, b"say added".to_vec()));
                }
                event.added.push(("options.txt".into(), b"no".to_vec()));
            }
        }
    }
    let fixture = Fixture::new(false);
    let world = fixture.root.join("world");
    let write = |name: &str, bytes: &str| {
        let path = world.join("datapacks").join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    };
    let format = horizon_core::version::DATA_PACK_FORMAT;
    for pack in ["high", "low"] {
        let meta = serde_json::json!({"pack": {"description": pack,
            "min_format": [format.0, format.1], "max_format": [format.0, format.1]}});
        write(&format!("{pack}/pack.mcmeta"), &meta.to_string());
        for name in ["hidden", "changed", "kept"] {
            let file = format!("{pack}/data/demo/function/{name}.mcfunction");
            write(&file, &format!("say {pack}"));
        }
    }
    write("high/options.txt", "new");
    let order = r#"{"enabled":["vanilla","file/low","file/high"],"disabled":[]}"#;
    fs::write(world.join("datapacks.json"), order).unwrap();
    with_mods(
        vec![ModEntry::new("options", Box::new(Options))].into(),
        || {
            let stack = crate::game::functions::pack_stack(
                &world,
                &fixture.root,
                &Default::default(),
                &Default::default(),
                true,
                &[],
                &[],
            );
            let store = DataStore::load(&stack.enabled_packs().collect::<Vec<_>>());
            for (name, said) in [
                ("hidden", "low"),
                ("changed", "replaced"),
                ("kept", "high"),
                ("added", "added"),
            ] {
                assert_eq!(
                    store.functions[&format!("demo:{name}")].lines,
                    [FunctionLine::Command(format!("say {said}"))],
                    "{name}"
                );
            }
            let high = stack.enabled_packs().find(|p| p.id == "file/high").unwrap();
            assert_eq!(high.read("options.txt").unwrap(), b"new");
            assert_eq!(high.description(), "high");
        },
    );
}

#[test]
fn contributed_packs_are_discoverable_and_only_selected_resources_apply() {
    for archive in [false, true] {
        let fixture = Fixture::new(archive);
        let sources = fixture.sources();
        with_finder(|| {
            let packs = discover(PackType::ClientResources, &sources);
            assert_eq!(packs.len(), 1);
            let infos = crate::game::packs::pack_infos(&fixture.root, &[], &packs);
            assert!(
                infos
                    .iter()
                    .any(|info| info.id == fixture.asset_id() && !info.required)
            );
            let base = fixture.root.join("base");
            fs::create_dir_all(base.join("assets/packmod/lang")).unwrap();
            fs::write(base.join(ASSET), b"base").unwrap();
            fs::write(base.join("assets/packmod/lang/hidden.json"), b"hidden").unwrap();
            let base = ResourceSource::directory(base);
            let off = packs::resources(base.clone(), &packs::enabled(&packs, &[])).unwrap();
            assert_eq!(off.read(ASSET).unwrap(), b"base");
            let selected = packs::enabled(&packs, &[fixture.asset_id()]);
            let on = packs::resources(base, &selected).unwrap();
            assert_eq!(on.read(ASSET).unwrap(), br#"{"packmod.optional":"first"}"#);
            assert!(on.read("assets/packmod/lang/hidden.json").is_err());

            let data = data_packs(&sources);
            assert_eq!(data.len(), 1);
            let world = fixture.root.join("world");
            fs::create_dir(&world).unwrap();
            let repository = data_repository(&world, &fixture.root, &data);
            assert!(horizon_client::datapack::enabled_ids(&world, &repository, &[]).is_empty());
            fs::write(
                world.join("datapacks.json"),
                serde_json::json!({
                    "enabled": [fixture.data_id()], "disabled": [],
                })
                .to_string(),
            )
            .unwrap();
            let stack = crate::game::functions::pack_stack(
                &world,
                &fixture.root,
                &Default::default(),
                &Default::default(),
                true,
                &[],
                &data,
            );
            let enabled = stack.enabled_packs().collect::<Vec<_>>();
            let store = DataStore::load(&enabled);
            assert_eq!(
                store.functions["packmod:probe"].lines,
                [FunctionLine::Command("say from-optional".into())]
            );
            if archive {
                assert!(!fixture.root.join("packmod").exists());
            }
        });
    }
}

#[test]
fn rediscovery_opens_the_new_archive_without_changing_old_readers() {
    let mut fixture = Fixture::new(true);
    let sources = fixture.sources();
    with_finder(|| {
        let old = discover(PackType::ClientResources, &sources);
        fixture.replace_asset();
        let new = discover(PackType::ClientResources, &sources);
        assert_eq!(
            old[0].source.open().unwrap().read(ASSET).unwrap(),
            br#"{"packmod.optional":"first"}"#
        );
        assert_eq!(
            new[0].source.open().unwrap().read(ASSET).unwrap(),
            br#"{"packmod.optional":"second"}"#
        );
        assert!(!fixture.root.join("packmod").exists());
    });
}

#[test]
fn refused_registrations_leave_the_repository_unchanged() {
    let fixture = Fixture::new(false);
    let mut registry = Registry::new(PackType::ClientResources, fixture.sources());
    let entry = |path: &str| {
        PackRegistration::new(
            Identifier::parse(path).unwrap(),
            PackType::ClientResources,
            mod_api::Text::translate("packmod.optional.title", vec![]),
        )
    };
    let valid = format!("packmod:{ASSET_PACK}");
    registry.add_pack_finders(entry(&valid)).unwrap();
    let mut refused = entry("packmod:missing");
    let mut title = mod_api::Text::literal("leaf");
    for _ in 1..513 {
        title = mod_api::Text::literal("parent").append(title);
    }
    refused.title = title;
    assert_eq!(
        registry.add_pack_finders(refused),
        Err(PackFinderError::Text(mod_api::TextFormError::TooDeep))
    );
    assert_eq!(registry.packs.len(), 1);
    for (path, error) in [
        (valid.as_str(), PackFinderError::Duplicate),
        ("packmod:../outside", PackFinderError::InvalidPath),
        ("absent:optional", PackFinderError::MissingPackage),
        ("packmod:missing", PackFinderError::InvalidMetadata),
    ] {
        assert_eq!(registry.add_pack_finders(entry(path)), Err(error));
        assert_eq!(registry.packs.len(), 1);
    }
    assert_eq!(
        registry.packs[0]
            .source
            .open()
            .unwrap()
            .read(ASSET)
            .unwrap(),
        br#"{"packmod.optional":"first"}"#
    );
}

#[test]
fn required_packs_keep_their_priority_and_cannot_be_cleared() {
    let fixture = Fixture::new(false);
    let sources = fixture.sources();
    with_finder_config(false, true, || {
        let mut all = discover(PackType::ClientResources, &sources);
        let optional = fixture.root.join("override");
        fs::create_dir_all(optional.join("assets/packmod/lang")).unwrap();
        fs::write(optional.join(ASSET), br#"{"packmod.optional":"override"}"#).unwrap();
        fs::write(
            optional.join("pack.mcmeta"),
            &fixture
                .files
                .iter()
                .find(|(name, _)| name == &format!("{ASSET_PACK}/pack.mcmeta"))
                .unwrap()
                .1,
        )
        .unwrap();
        all.push(
            packs::pack_for(
                "file/override".into(),
                Text::translate("packmod.optional.title", &[]),
                Source::Dir(optional),
                packs::RESOURCE_FORMAT,
            )
            .unwrap(),
        );
        assert!(!packs::able_to_clear_any_pack(&all, &[]));
        let empty = ResourceSource::directory(fixture.root.join("base"));
        let required = packs::enabled(&all, &[]);
        assert_eq!(
            packs::resources(empty.clone(), &required)
                .unwrap()
                .read(ASSET)
                .unwrap(),
            br#"{"packmod.optional":"first"}"#
        );
        let selected = ["file/override".to_owned()];
        assert!(packs::able_to_clear_any_pack(&all, &selected));
        assert_eq!(
            packs::resources(empty, &packs::enabled(&all, &selected))
                .unwrap()
                .read(ASSET)
                .unwrap(),
            br#"{"packmod.optional":"override"}"#
        );
        let info = all[0].selection.as_ref().unwrap();
        let model = packs::SelectionModel::new(vec![info.selectable()], &[]);
        assert!(!model.can_unselect(true, 0));

        let data = data_packs(&sources);
        let mut options = horizon_client::title::WorldOptions::default();
        options.data_packs.push("file/already_installed".into());
        options.set_additional_data_packs(data.clone().into());
        assert!(options.data_packs.contains(&fixture.data_id()));
        assert!(
            options
                .data_packs
                .contains(&"file/already_installed".into())
        );
        assert!(options.data_packs.contains(&"vanilla".into()));
        let world = fixture.root.join("world");
        let repository = data_repository(&world, &fixture.root, &data);
        assert!(
            horizon_client::datapack::enabled_ids(&world, &repository, &[])
                .contains(&fixture.data_id())
        );
    });
}

#[test]
fn contributed_experiments_supply_the_chosen_world_flags() {
    let mut fixture = Fixture::new(true);
    fixture.add_feature_flag();
    with_finder_config(true, false, || {
        let data = data_packs(&fixture.sources());
        let features = horizon_client::datapack::feature_repository(&fixture.root, &data);
        assert_eq!(features.len(), 1);
        assert_eq!(features[0].id, fixture.data_id());
        let mut options = horizon_client::title::WorldOptions::default();
        options.set_additional_data_packs(data.into());
        assert_eq!(
            options.enabled_features(&fixture.root),
            ["minecraft:vanilla"]
        );
        options.data_packs.push(fixture.data_id());
        assert_eq!(
            options.enabled_features(&fixture.root),
            ["minecraft:trade_rebalance", "minecraft:vanilla"]
        );
    });
}

#[test]
#[ignore = "daily"]
fn registered_data_commands_respect_flags_required_packs_and_default_priority() {
    let mut ran = 0;
    for (feature, required) in [(false, false), (false, true), (true, false)] {
        let mut fixture = Fixture::new(false);
        if feature {
            fixture.add_feature_flag();
        }
        with_finder_config(feature, required, || {
            crate::game::native_entity_refs::tests::with_game(|game| {
                ran += 1;
                let world = fixture.root.join("world");
                let user = world.join("datapacks/user");
                fs::create_dir_all(user.join("data/packmod/function")).unwrap();
                fs::write(
                    user.join("pack.mcmeta"),
                    br#"{"pack":{"description":"User override fixture"}}"#,
                )
                .unwrap();
                fs::write(
                    user.join("data/packmod/function/probe.mcfunction"),
                    b"say from-user\n",
                )
                .unwrap();
                game.world_root = world;
                game.mods = fixture.sources();
                game.set_allow_commands(true);
                game.reload_datapacks(false, &[]).unwrap();
                assert!(game.run_command("datapack list"));
                let enable = format!("datapack enable \"{}\"", fixture.data_id());
                let disable = format!("datapack disable \"{}\"", fixture.data_id());
                if feature {
                    assert!(!game.run_command(&enable));
                    assert!(!game.fns.enabled().contains(&fixture.data_id()));
                    let flags = vec![
                        "minecraft:vanilla".into(),
                        "minecraft:trade_rebalance".into(),
                    ];
                    game.level.enabled_features = flags.clone().into();
                    game.reload_datapacks(false, &flags).unwrap();
                    assert!(game.fns.enabled().contains(&fixture.data_id()));
                    assert!(!game.run_command(&disable));
                    assert!(game.fns.enabled().contains(&fixture.data_id()));
                } else if required {
                    assert!(game.fns.enabled().contains(&fixture.data_id()));
                    assert!(!game.run_command(&disable));
                    assert!(game.fns.enabled().contains(&fixture.data_id()));
                } else {
                    assert!(!game.fns.enabled().contains(&fixture.data_id()));
                    assert!(game.run_command(&enable));
                    assert_eq!(
                        game.fns.store.functions["packmod:probe"].lines,
                        [FunctionLine::Command("say from-user".into())]
                    );
                    assert!(game.run_command(&disable));
                    assert!(game.run_command(&format!("{enable} last")));
                    assert_eq!(
                        game.fns.store.functions["packmod:probe"].lines,
                        [FunctionLine::Command("say from-optional".into())]
                    );
                }
            });
        });
    }
    assert_eq!(ran, 3, "every prepared-resource case must run");
}

#[test]
#[ignore = "daily"]
fn a_mods_pack_is_on_the_screen_and_applies_through_client_reload() {
    // Reload publishes a language just as the other game fixtures do. Keep this
    // fixture's publications visible locally, not at the mercy of their reloads.
    let _language =
        horizon_client::lang::isolate_publication(horizon_client::lang::Language::of("en_us", []));
    let mut fixture = Fixture::new(true);
    let mut ran = false;
    with_finder(|| {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            ran = true;
            game.mods = fixture.sources();
            let staged = crate::game::packs::stage_pack(
                &game.vanilla_root(),
                &[],
                &[],
                &game.mods,
                game.register_client_reload_listeners(),
                &[],
                &[],
                &game.pack.assets,
                &game.res,
                &game.worker_context(),
                false,
                false,
                &crate::game::Progress::new(),
            )
            .unwrap();
            game.apply_staged_pack(staged).unwrap();
            assert_eq!(
                horizon_client::lang::get("packmod.optional.title"),
                "Optional example"
            );
            assert_eq!(
                horizon_client::lang::get("packmod.optional"),
                "packmod.optional"
            );
            game.refresh_pack_lists();
            assert!(
                game.ui
                    .options
                    .pack_infos
                    .iter()
                    .any(|info| info.id == fixture.asset_id())
            );
            game.settings.resource_packs = vec![fixture.asset_id()];
            for expected in ["first", "second"] {
                let listeners = game.register_client_reload_listeners();
                let staged = crate::game::packs::stage_pack(
                    &game.vanilla_root(),
                    &game.settings.resource_packs,
                    &[],
                    &game.mods,
                    listeners,
                    &[],
                    &[],
                    &game.pack.assets,
                    &game.res,
                    &game.worker_context(),
                    false,
                    false,
                    &crate::game::Progress::new(),
                )
                .unwrap();
                assert_eq!(staged.language.get("packmod.optional"), Some(expected));
                game.apply_staged_pack(staged).unwrap();
                assert_eq!(horizon_client::lang::get("packmod.optional"), expected);
                assert!(
                    !game
                        .options
                        .resources
                        .join(format!("{ASSET_PACK}/{ASSET}"))
                        .exists()
                );
                if expected == "first" {
                    fixture.replace_asset();
                }
            }
        });
    });
    assert!(ran, "the prepared-resource fixture must run this case");
}

#[test]
fn hidden_optional_data_pack_is_command_selectable_and_loads_its_function() {
    let fixture = Fixture::new(false);
    with_finder_hidden(false, false, true, || {
        let data = data_packs(&fixture.sources());
        assert_eq!(data.len(), 1);
        let mut info = data[0].selection.clone().unwrap();
        assert!(info.hidden);
        assert!(!info.required);
        info.title = Text::literal("Optional data fixture");
        let atlas = horizon_client::hud::HudAtlas::build(&ResourceSource::directory(
            "/nonexistent/horizon-test-assets".into(),
        ))
        .unwrap();
        let m = horizon_client::screen_draw::Measure(&atlas.font);
        let drawn_labels = |info| {
            let screen = horizon_client::pack_screen::PackScreen::new(
                &m,
                Text::literal("Data packs"),
                480,
                320,
                false,
                vec![info],
                &[],
            );
            screen
                .draw(&m, (0, 0), 0, 0)
                .into_iter()
                .filter_map(|draw| {
                    if let horizon_client::screen_draw::Draw::Text { text, .. } = draw {
                        Some(text.plain())
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
        };
        assert!(
            !drawn_labels(info.clone())
                .iter()
                .any(|s| s == "Optional data fixture")
        );
        info.hidden = false;
        assert!(
            drawn_labels(info)
                .iter()
                .any(|s| s == "Optional data fixture")
        );

        let world = fixture.root.join("world");
        fs::create_dir(&world).unwrap();
        let repository = data_repository(&world, &fixture.root, &data);
        assert!(
            repository
                .iter()
                .any(|p| p.id == "mod/packmod:data/packmod/datapacks/optional")
        );
        assert!(horizon_client::datapack::enabled_ids(&world, &repository, &[]).is_empty());
        fs::write(
            world.join("datapacks.json"),
            r#"{"enabled":["mod/packmod:data/packmod/datapacks/optional"],"disabled":[]}"#,
        )
        .unwrap();
        let stack = crate::game::functions::pack_stack(
            &world,
            &fixture.root,
            &Default::default(),
            &Default::default(),
            true,
            &[],
            &data,
        );
        let enabled = stack.enabled_packs().collect::<Vec<_>>();
        let store = DataStore::load(&enabled);
        assert_eq!(
            store.functions["packmod:probe"].lines,
            [FunctionLine::Command("say from-optional".into())]
        );
    });
}

/// A bundled pack is opened as the package's checks read it: an entry its END record leaves
/// out (one the checks would refuse, here for its `\` separators) is never mounted.
#[test]
fn a_bundled_pack_entry_past_the_end_count_is_not_mounted() {
    let mut fixture = Fixture::new(true);
    fixture.files.push((
        format!("{DATA_PACK}/data\\packmod\\function\\hidden.mcfunction"),
        b"say hidden\n".to_vec(),
    ));
    fixture.publish();
    assert!(horizon_mod_package::Package::read(&fixture.package).is_err());
    let mut bytes = fs::read(&fixture.package).unwrap();
    let end = bytes.len() - 22;
    let count = u16::from_le_bytes([bytes[end + 8], bytes[end + 9]]) - 1;
    bytes[end + 8..end + 10].copy_from_slice(&count.to_le_bytes());
    bytes[end + 10..end + 12].copy_from_slice(&count.to_le_bytes());
    fs::write(&fixture.package, &bytes).unwrap();
    let mut registry = Registry::new(PackType::ServerData, fixture.sources());
    let found = registry.add_pack_finders(PackRegistration::new(
        Identifier::parse(&format!("packmod:{DATA_PACK}")).unwrap(),
        PackType::ServerData,
        mod_api::Text::translate("packmod.optional.title", vec![]),
    ));
    assert!(found.is_err());
}

/// A package replaced on disk after it was loaded is checked again before a reload mounts it, and
/// the archive mounted is the one checked: an entry name the package's checks refuse (here a `\`
/// separator) leaves the repository without the pack, though the archive still lists every entry
/// its END record counts.
#[test]
fn a_replaced_package_the_package_checks_refuse_is_not_mounted() {
    let mut fixture = Fixture::new(true);
    let sources = fixture.sources();
    let registration = || {
        PackRegistration::new(
            Identifier::parse(&format!("packmod:{DATA_PACK}")).unwrap(),
            PackType::ServerData,
            mod_api::Text::translate("packmod.optional.title", vec![]),
        )
    };
    let mut loaded = Registry::new(PackType::ServerData, sources.clone());
    loaded.add_pack_finders(registration()).unwrap();
    assert_eq!(loaded.packs.len(), 1);
    assert_eq!(
        loaded.packs[0]
            .source
            .open()
            .unwrap()
            .read("data/packmod/function/probe.mcfunction")
            .unwrap(),
        b"say from-optional\n"
    );

    fixture.files.push((
        format!("{DATA_PACK}/data\\packmod\\function\\hidden.mcfunction"),
        b"say hidden\n".to_vec(),
    ));
    fixture.publish();
    // The package's own checks refuse what the path holds now, and it is still the loaded one.
    assert!(horizon_mod_package::Package::read(&fixture.package).is_err());
    let mut reloaded = Registry::new(PackType::ServerData, sources);
    assert!(reloaded.add_pack_finders(registration()).is_err());
    assert!(reloaded.packs.is_empty());
}

/// A file put in a package's place is refused before it is mounted when its manifest names another
/// mod: the package itself passes the checks, so only the id the location names can refuse it.
#[test]
fn a_replaced_package_that_names_another_mod_is_not_mounted() {
    let mut fixture = Fixture::new(true);
    let sources = fixture.sources();
    let manifest = fixture
        .files
        .iter_mut()
        .find(|(name, _)| name == "horizon-mod.toml")
        .unwrap();
    manifest.1 = b"id='thief'\nname='Pack mod'\nversion='1'\napi='0.2'\ncapabilities=['registries']\nnamespaces=['packmod']\n"
        .to_vec();
    fixture.publish();
    // A valid package, declaring the namespace its files sit in: only its id tells it apart.
    assert!(horizon_mod_package::Package::read(&fixture.package).is_ok());
    let mut reloaded = Registry::new(PackType::ServerData, sources);
    let found = reloaded.add_pack_finders(PackRegistration::new(
        Identifier::parse(&format!("packmod:{DATA_PACK}")).unwrap(),
        PackType::ServerData,
        mod_api::Text::translate("packmod.optional.title", vec![]),
    ));
    assert!(found.is_err());
    assert!(reloaded.packs.is_empty());
}

/// Fragmentum's layer: `config/<mod id>/` as a required pack at the top, read from disk at each
/// discovery and reload, any file a pack holds (a function here), `pack.mcmeta` written when the
/// folder has none. A path leaving the folder is refused.
#[test]
fn a_config_folder_pack_is_read_from_disk_at_the_top() {
    struct Layer;
    #[mod_api::__subscriptions]
    impl Hooks for Layer {
        fn add_pack_finders(&self, host: HostSide<'_>, event: &mut AddPackFindersEvent<'_>) {
            // A mod's own settings can say which packs to add, before any game exists too.
            let settings = mod_api::ConfigPath::new("packmod.json").unwrap();
            let files = match &host {
                HostSide::Client(host) => host.config_files(),
                HostSide::Server(host) => host.config_files(),
            };
            assert!(files.stat(&settings).unwrap().is_none());
            let kind = event.packs.pack_type();
            let mut pack = PackRegistration::new(
                Identifier::parse("packmod:").unwrap(),
                kind,
                mod_api::Text::literal("Layer"),
            );
            pack.always_active = true;
            pack.position = PackPosition::Top;
            event.packs.add_config_pack_finders(pack.clone()).unwrap();
            pack.location = Identifier::parse("packmod:../escape").unwrap();
            assert_eq!(
                event.packs.add_config_pack_finders(pack.clone()),
                Err(PackFinderError::InvalidPath)
            );
            pack.location = Identifier::parse("absent:layer").unwrap();
            assert_eq!(
                event.packs.add_config_pack_finders(pack),
                Err(PackFinderError::MissingPackage)
            );
        }
    }
    let fixture = Fixture::new(false);
    let sources = fixture.sources();
    let game_dir = fixture.root.join("game");
    crate::game::options::TEST_GAME_DIR.set(Some(game_dir.clone()));
    with_mods(
        vec![ModEntry::new("packmod", Box::new(Layer))].into(),
        || {
            let layer = game_dir.join("config/packmod");
            let packs = discover(PackType::ServerData, &sources);
            assert!(
                layer.join("pack.mcmeta").is_file(),
                "the folder and its metadata are made"
            );
            assert_eq!(packs.len(), 1);
            let selection = packs[0].selection.as_ref().unwrap();
            assert!(selection.required);
            assert_eq!(selection.position, Position::Top);
            fs::create_dir_all(layer.join("data/packmod/function")).unwrap();
            fs::write(
                layer.join("data/packmod/function/layer.mcfunction"),
                "say one\n",
            )
            .unwrap();
            let function = |data: &[std::sync::Arc<DataPack>]| {
                // Required: every world selects it, with no `datapacks.json` of its own.
                let world = fixture.root.join("world");
                let repository = data_repository(&world, &fixture.root, data);
                assert!(
                    horizon_client::datapack::enabled_ids(&world, &repository, &[])
                        .contains(&"mod_config/packmod:".to_owned())
                );
                let packs = data.iter().map(|p| &**p).collect::<Vec<_>>();
                DataStore::load(&packs).functions["packmod:layer"]
                    .lines
                    .clone()
            };
            assert_eq!(
                function(&data_packs(&sources)),
                [FunctionLine::Command("say one".into())]
            );
            // An edit on disk is what the next load reads.
            fs::write(
                layer.join("data/packmod/function/layer.mcfunction"),
                "say two\n",
            )
            .unwrap();
            assert_eq!(
                function(&data_packs(&sources)),
                [FunctionLine::Command("say two".into())]
            );
            // The client half: the same folder's assets.
            fs::create_dir_all(layer.join("assets/packmod/lang")).unwrap();
            fs::write(layer.join(ASSET), br#"{"k":"layer"}"#).unwrap();
            let packs = discover(PackType::ClientResources, &sources);
            fs::create_dir_all(fixture.root.join("base")).unwrap();
            let base = ResourceSource::directory(fixture.root.join("base"));
            let on = packs::resources(base, &packs::enabled(&packs, &[])).unwrap();
            assert_eq!(on.read(ASSET).unwrap(), br#"{"k":"layer"}"#);
        },
    );
    crate::game::options::TEST_GAME_DIR.set(None);
}

/// The packs of a folder of the game folder are every world's: on until turned off, over a pack of
/// the world with the same name, with the overlays for this data format, and off in a new world
/// that left them out.
#[test]
fn a_mod_offers_a_folder_of_data_packs_to_every_world() {
    struct Shared;
    #[mod_api::__subscriptions]
    impl Hooks for Shared {
        fn add_pack_finders(&self, _host: HostSide<'_>, event: &mut AddPackFindersEvent<'_>) {
            event.packs.add_data_pack_folder("shared/packs").unwrap();
            for outside in ["../packs", "", "C:/packs"] {
                let refused = event.packs.add_data_pack_folder(outside);
                if event.packs.pack_type() == PackType::ServerData {
                    assert_eq!(refused, Err(PackFinderError::InvalidPath), "{outside}");
                }
            }
        }
    }
    let fixture = Fixture::new(false);
    let sources = fixture.sources();
    let game_dir = fixture.root.join("game");
    crate::game::options::TEST_GAME_DIR.set(Some(game_dir.clone()));
    let shared = game_dir.join("shared/packs");
    let world = fixture.root.join("world");
    let format = horizon_core::version::DATA_PACK_FORMAT;
    let formats = serde_json::json!({"directory": "newer",
        "min_format": [format.0, format.1], "max_format": [format.0, format.1]});
    let meta = serde_json::json!({
        "pack": {"description": "Shared", "min_format": [format.0, format.1],
            "max_format": [format.0, format.1]},
        "overlays": {"entries": [formats]},
    })
    .to_string();
    let write = |pack: PathBuf, says: &str| {
        for (name, bytes) in [
            ("pack.mcmeta", meta.as_str()),
            ("data/demo/function/who.mcfunction", says),
        ] {
            let path = pack.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
    };
    write(world.join("datapacks/same"), "say world");
    write(shared.join("same"), "say shared");
    let newer = shared.join("same/newer/data/demo/function");
    fs::create_dir_all(&newer).unwrap();
    fs::write(newer.join("over.mcfunction"), "say overlay").unwrap();
    fs::create_dir_all(shared.join("no_pack")).unwrap();
    let mut zip = zip::ZipWriter::new(fs::File::create(shared.join("two.zip")).unwrap());
    zip.start_file("pack.mcmeta", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(meta.as_bytes()).unwrap();
    zip.finish().unwrap();

    let mods = vec![ModEntry::new("shared", Box::new(Shared))];
    with_mods(mods.into(), || {
        assert!(discover(PackType::ClientResources, &sources).is_empty());
        let data = data_packs(&sources);
        let ids: Vec<_> = data.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["file/same", "file/two.zip"]);
        assert_eq!(
            data[0].selection.as_ref().unwrap().source,
            ScreenSource::World
        );
        let repository = data_repository(&world, &fixture.root, &data);
        assert_eq!(repository.iter().filter(|p| p.id == "file/same").count(), 1);
        let enabled = || horizon_client::datapack::enabled_ids(&world, &repository, &[]);
        assert_eq!(enabled(), ["file/same", "file/two.zip"]);
        let store = DataStore::load(&repository.iter().collect::<Vec<_>>());
        for (name, says) in [("who", "say shared"), ("over", "say overlay")] {
            let lines = &store.functions[&format!("demo:{name}")].lines;
            assert_eq!(*lines, [FunctionLine::Command(says.into())]);
        }

        // Create World has them on; the one its screen left out stays off in the new world.
        let mut options = horizon_client::title::WorldOptions::default();
        options.set_additional_data_packs(data.clone().into());
        assert_eq!(options.data_packs, ["vanilla", "file/same", "file/two.zip"]);
        options.data_packs.retain(|id| id != "file/same");
        let new_world = fixture.root.join("new");
        let picked = fixture.root.join("picked");
        fs::create_dir(&picked).unwrap();
        horizon_client::datapack::install(&picked, &new_world, &options.data_packs, &data).unwrap();
        let repository = data_repository(&new_world, &fixture.root, &data);
        assert_eq!(
            horizon_client::datapack::enabled_ids(&new_world, &repository, &[]),
            ["file/two.zip"]
        );
    });
    crate::game::options::TEST_GAME_DIR.set(None);
}

/// Another `FolderRepositorySource` for resource packs: a folder under `resourcepacks/` names its
/// packs by their path there, any other by their name, below one the player has.
#[test]
#[ignore = "daily"]
fn a_mod_offers_the_packs_of_a_folder() {
    struct Folders;
    #[mod_api::__subscriptions]
    impl Hooks for Folders {
        fn add_pack_finders(&self, _host: HostSide<'_>, event: &mut AddPackFindersEvent<'_>) {
            for folder in [
                "resourcepacks/pvp",
                "resourcepacks/pvp/deep",
                "more",
                "absent",
            ] {
                event.packs.add_resource_pack_folder(folder).unwrap();
            }
            if event.packs.pack_type() == PackType::ClientResources {
                for (folder, refusal) in [
                    ("../packs", PackFinderError::InvalidPath),
                    ("C:/packs", PackFinderError::InvalidPath),
                    ("resourcepacks", PackFinderError::Duplicate),
                ] {
                    let refused = event.packs.add_resource_pack_folder(folder);
                    assert_eq!(refused, Err(refusal), "{folder}");
                }
            }
        }
    }
    let fixture = Fixture::new(false);
    let sources = fixture.sources();
    let game_dir = fixture.root.join("game");
    crate::game::options::TEST_GAME_DIR.set(Some(game_dir.clone()));
    for pack in [
        "resourcepacks/own",
        "resourcepacks/pvp/fast",
        "resourcepacks/pvp/deep/low",
        "more/own",
        "more/extra",
    ] {
        let dir = game_dir.join(pack);
        fs::create_dir_all(&dir).unwrap();
        let meta = r#"{"pack":{"description":"","pack_format":97}}"#;
        fs::write(dir.join("pack.mcmeta"), meta).unwrap();
    }
    let mods = vec![ModEntry::new("folders", Box::new(Folders))];
    with_mods(mods.into(), || {
        let packs = discover(PackType::ClientResources, &sources);
        let ids: Vec<&str> = packs.iter().map(|pack| pack.id.as_str()).collect();
        assert_eq!(ids, ["file/pvp/fast", "file/pvp/deep/low", "file/extra"]);
        assert!(discover(PackType::ServerData, &sources).is_empty());
    });
    crate::game::options::TEST_GAME_DIR.set(None);
}
