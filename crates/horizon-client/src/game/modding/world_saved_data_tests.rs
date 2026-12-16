#![cfg(test)]
//! `world_saved_data_read` / `world_saved_data_write`: a mod's `SavedData` file in the world's
//! `data/` folder, gzipped NBT `{data, DataVersion}`, under a name its id starts.
use super::native_entity_refs::tests::with_game;
use horizon_client::crash::{ModCall, enter_native_mod};
use horizon_core::nbt::{Compound, Tag};
use mod_api::ConfigFileError;

fn as_mod<R>(id: &'static str, f: impl FnOnce() -> R) -> R {
    mod_platform::__private::initialize().unwrap();
    let _call = enter_native_mod(ModCall {
        id,
        hook: "level_save",
        part: None,
    });
    f()
}

#[test]
#[ignore = "daily"]
fn a_mod_keeps_its_saved_data_in_the_worlds_data_folder() {
    with_game(|game| {
        let world = tempfile::tempdir().unwrap();
        game.world_root = world.path().to_owned();
        let mut overlays = Compound::new();
        overlays.insert("overlays".into(), Tag::List(Vec::new()));
        as_mod("underlay", || {
            assert_eq!(
                game.world_saved_data_read("underlays"),
                Err(ConfigFileError::NotFound)
            );
            game.world_saved_data_write("underlays", &overlays).unwrap();
            assert_eq!(
                game.world_saved_data_read("underlays"),
                Ok(overlays.clone())
            );
            for name in ["", "../underlays", "underlay/x", "Underlays", ".underlay"] {
                assert_eq!(
                    game.world_saved_data_write(name, &overlays),
                    Err(ConfigFileError::InvalidPath),
                    "{name:?}"
                );
            }
            assert_eq!(
                game.world_saved_data_read("raids"),
                Err(ConfigFileError::NotOwned),
                "vanilla's own file is not the mod's"
            );
        });
        // As vanilla's `SavedDataStorage` writes it: the compound under `data`, beside the
        // game's data version.
        let root = horizon_client::save::read_dat(&world.path().join("data/underlays.dat"));
        let root = root.expect("a gzipped NBT file");
        assert_eq!(root.get("data"), Some(&Tag::Compound(overlays.clone())));
        assert_eq!(
            root.get("DataVersion"),
            Some(&Tag::Int(horizon_world::DATA_VERSION))
        );
        as_mod("other", || {
            assert_eq!(
                game.world_saved_data_read("underlays"),
                Err(ConfigFileError::NotOwned)
            );
        });
        game.world_root.clear();
        as_mod("underlay", || {
            assert_eq!(
                game.world_saved_data_read("underlays"),
                Err(ConfigFileError::NoWorld)
            );
        });
        assert_eq!(
            game.world_saved_data_read("underlays"),
            Err(ConfigFileError::NoCallingMod)
        );
    });
}
