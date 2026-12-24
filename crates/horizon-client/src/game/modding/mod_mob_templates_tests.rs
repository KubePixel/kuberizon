//! A content mod's types over the creeper, enderman and drowned templates, in a ticking level:
//! the creeper swells and blasts, the enderman teleports and carries, the drowned swims.
use super::native_entity_refs::tests::{prepare_entity_ticking_neighborhood, with_game_at};
use horizon_client::mobs::Species;
use horizon_core::geometry::Vec3;
use horizon_core::position::ChunkPos;
use std::path::PathBuf;
use std::sync::Arc;

fn template_root(scratch: &std::path::Path) -> PathBuf {
    let base = PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let dir = scratch.join("tpl");
    for (name, text) in [
        (
            "horizon-mod.toml",
            "id = \"tpl\"\nname = \"tpl\"\nversion = \"1.0\"\napi = \"0.2\"\ncapabilities = [\"registries\"]\nnamespaces = []\n",
        ),
        (
            "data/tpl/horizon/entity_type/swell.json",
            r#"{"template":"minecraft:creeper"}"#,
        ),
        (
            "data/tpl/horizon/entity_type/blink.json",
            r#"{"template":"minecraft:enderman"}"#,
        ),
        (
            "data/tpl/horizon/entity_type/diver.json",
            r#"{"template":"minecraft:drowned"}"#,
        ),
    ] {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let package = horizon_mod_package::Package::read(&dir).unwrap();
    let tpl = horizon_client::mod_content::ContentMod {
        id: package.manifest.id.clone(),
        content: horizon_mod_package::content::Content::read(&dir, &package.manifest).unwrap(),
        jars: Vec::new(),
    };
    let inventory =
        horizon_mod_package::enabled::EnabledMods::new([("tpl".to_owned(), mod_api::Side::Both)]);
    horizon_client::mod_content::resource_root(
        &base,
        std::path::Path::new(""),
        &[tpl],
        &scratch.join("cache"),
        &inventory,
    )
    .unwrap()
}

/// A frozen serving level stepped by hand, a stone floor at y 99, survival, hard difficulty, and
/// the player at `player`.
fn field(game: &mut super::Game<'_>, player: Vec3) {
    game.options.dedicated = Some(Vec::new());
    game.build_registries();
    game.set_allow_commands(true);
    game.world
        .chunks
        .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
    game.block_ticks
        .add_empty_chunk(ChunkPos::new(0, 0))
        .unwrap();
    prepare_entity_ticking_neighborhood(game, ChunkPos::new(0, 0));
    for command in [
        "tick freeze",
        "forceload add -32 -32 31 31",
        "fill -31 99 -31 31 99 31 stone",
    ] {
        assert!(game.run_command(command), "{command}");
    }
    game.creative = false;
    game.ui.difficulty = 3;
    // mobGriefing is on by default.
    assert!(
        game.ui
            .rules
            .bool_at(horizon_client::gamerules::vanilla::MOB_GRIEFING)
    );
    game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, player).unwrap());
}

fn step(game: &mut super::Game<'_>, ticks: usize) {
    for _ in 0..ticks {
        assert!(game.run_command("tick step 1"));
        game.tick_server(false).unwrap();
    }
}

fn summon(game: &mut super::Game<'_>, kind: &str, at: [f64; 3]) {
    let command = format!(
        "summon {kind} {} {} {} {{PersistenceRequired:1b}}",
        at[0], at[1], at[2]
    );
    assert!(game.run_command(&command), "{command}");
}

fn mob<'a>(game: &'a super::Game<'_>, kind: &str) -> Option<&'a horizon_client::mobs::Mob> {
    game.mobs.iter().find(|m| m.kind.id == kind && !m.removed)
}

fn in_template_game(test: impl FnOnce(&mut super::Game<'_>)) {
    let scratch = std::env::temp_dir().join(format!("horizon-mod-tpl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let root = template_root(&scratch);
    let mods: mod_api::Mods = Vec::new().into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game_at(root, test);
    });
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
#[ignore = "daily"]
fn a_mod_creeper_swells_and_blasts_a_wall() {
    crate::game::in_own_process(
        "game::mod_mob_templates_tests::a_mod_creeper_swells_and_blasts_a_wall",
        || {
            in_template_game(|game| {
                field(game, Vec3::new(4.5, 100.0, 4.5));
                assert!(game.run_command("fill 5 100 7 8 101 7 dirt"));
                summon(game, "tpl:swell", [6.5, 100.0, 5.5]);
                assert_eq!(mob(game, "tpl:swell").unwrap().species(), Species::Creeper);
                let dirt = |game: &super::Game<'_>| {
                    (5..=8)
                        .flat_map(|x| (100..=101).map(move |y| (x, y)))
                        .filter(|&(x, y)| &*game.block_name([x, y, 7]) == "minecraft:dirt")
                        .count()
                };
                assert_eq!(dirt(game), 8);
                // It saves its template's state: Fuse, ExplosionRadius, powered.
                let index = game
                    .mobs
                    .iter()
                    .position(|m| m.kind.id == "tpl:swell")
                    .unwrap();
                let saved = game.mob_tree_nbt(index);
                assert_eq!(
                    saved.get("id"),
                    Some(&horizon_core::nbt::Tag::String("tpl:swell".into()))
                );
                for key in ["Fuse", "ExplosionRadius", "powered"] {
                    assert!(saved.get(key).is_some(), "{key} saved");
                }
                step(game, 120);
                assert!(mob(game, "tpl:swell").is_none(), "the creeper exploded");
                assert!(dirt(game) < 8, "the blast broke blocks (mobGriefing on)");
            });
        },
    );
}

#[test]
#[ignore = "daily"]
fn a_mod_enderman_teleports_when_hurt_or_wet_and_picks_up_a_block() {
    crate::game::in_own_process(
        "game::mod_mob_templates_tests::a_mod_enderman_teleports_when_hurt_or_wet_and_picks_up_a_block",
        || {
            in_template_game(|game| {
                field(game, Vec3::new(-28.5, 100.0, -28.5));
                // Hurt: it teleports away from where it stood (vanilla skips one hit in ten).
                summon(game, "tpl:blink", [10.5, 100.0, 10.5]);
                let before = mob(game, "tpl:blink").unwrap().position;
                let mut moved = false;
                for _ in 0..12 {
                    // A hit inside the 20 invulnerable ticks of the last is refused.
                    game.run_command("damage @e[type=tpl:blink,limit=1] 1 minecraft:generic");
                    step(game, 21);
                    let after = mob(game, "tpl:blink").unwrap().position;
                    moved |= (after.x - before.x).hypot(after.z - before.z) > 0.5;
                    if moved {
                        break;
                    }
                }
                assert!(moved, "hurt: it never teleported from {before:?}");
                // Wet: water on its cell makes it teleport as well.
                assert!(game.run_command("kill @e[type=tpl:blink]"));
                step(game, 2);
                summon(game, "tpl:blink", [-10.5, 100.0, 10.5]);
                let before = mob(game, "tpl:blink").unwrap().position;
                assert!(game.run_command("setblock -11 100 10 water"));
                assert!(game.run_command("setblock -10 100 10 water"));
                step(game, 60);
                let after = mob(game, "tpl:blink").unwrap().position;
                assert!(
                    (after.x - before.x).hypot(after.z - before.z) > 0.5,
                    "wet: {before:?} -> {after:?}"
                );
                // Carry: one shut in by grass, at night so that no daylight makes it teleport. It
                // tries every 20 ticks on average, and one try in four at least finds a block.
                assert!(game.run_command("kill @e[type=tpl:blink]"));
                step(game, 2);
                assert!(game.run_command("time set midnight"));
                assert!(game.run_command("fill 19 100 -21 21 102 -19 grass_block"));
                assert!(game.run_command("fill 20 100 -20 20 102 -20 air"));
                summon(game, "tpl:blink", [20.5, 100.0, -19.5]);
                let picked = (0..2400).any(|_| {
                    step(game, 1);
                    mob(game, "tpl:blink").unwrap().extra.carried.is_some()
                });
                assert!(picked, "it picked up a block");
            });
        },
    );
}

#[test]
#[ignore = "daily"]
fn a_mod_drowned_swims_in_water() {
    crate::game::in_own_process(
        "game::mod_mob_templates_tests::a_mod_drowned_swims_in_water",
        || {
            in_template_game(|game| {
                field(game, Vec3::new(-28.5, 100.0, -28.5));
                assert!(game.run_command("fill 8 100 8 14 105 14 water"));
                summon(game, "tpl:diver", [11.5, 104.0, 11.5]);
                step(game, 60);
                let m = mob(game, "tpl:diver").unwrap();
                assert_eq!(m.species(), Species::Drowned);
                assert!(m.fluids.in_water, "in the water at {:?}", m.position);
                assert!(
                    m.position.y > 100.0 && m.position.y < 106.0,
                    "{:?}",
                    m.position
                );
            });
        },
    );
}
