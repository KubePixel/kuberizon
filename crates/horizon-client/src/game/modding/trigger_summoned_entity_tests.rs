#![cfg(test)]
//! `PlayerRef::trigger_summoned_entity` (`player_trigger_summoned_entity`): vanilla's
//! `SummonedEntityTrigger.trigger` for an entity a mod summoned.
use crate::game::game_tests::tests::server_game;
use crate::game::native_entity_refs::tests::bind_local_player;
use horizon_client::{chunk::Chunk, mobs::spawn_rules::Reason, motion::PlayerMotion};
use horizon_core::geometry::Vec3;
use mod_api::TriggerCriterionError;

const ADV: &str = "minecraft:nether/summon_wither";
const SHEARED: &str = "minecraft:husbandry/remove_wolf_armor";
const UUID: u128 = (414u128 << 96) | 1;

#[test]
#[ignore = "daily"]
fn a_mods_wither_grants_withering_heights() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    game.options.dedicated = None;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(4.5, 64.0, 4.5)).unwrap());
    bind_local_player(&mut game, 1, UUID);
    game.world_root = std::env::temp_dir().join(format!(
        "horizon-summoned-trigger-world-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&game.world_root);
    game.build_registries();
    game.set_allow_commands(true);
    assert!(game.run_command("reload"));
    assert!(game.adv.tree.get(ADV).is_some(), "the built-in advancement");
    game.world
        .chunks
        .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));
    let mut spawn = |kind: &str| {
        let site = super::creatures::SpawnSite::Finalizing(Reason::Command);
        let id = game.spawn_mob(kind, [6.5, 64.0, 6.5], true, site).unwrap();
        game.entity(id).unwrap()
    };
    let cow = spawn("minecraft:cow");
    let wither = spawn("minecraft:wither");
    let player = game.player(UUID).expect("the player's handle");

    // summon_wither's `entity` predicate is `minecraft:wither`: a cow grants nothing.
    assert_eq!(game.player_trigger_summoned_entity(player, cow), Ok(()));
    assert!(!game.adv.progress.has(ADV, "summoned"));
    assert_eq!(game.player_trigger_summoned_entity(player, wither), Ok(()));
    assert!(game.adv.progress.has(ADV, "summoned"));

    let stale = mod_api::EntityRef::new(
        mod_api::WorldEpoch::new(wither.epoch().get().wrapping_add(1)),
        wither.id(),
    );
    assert_eq!(
        game.player_trigger_summoned_entity(player, stale),
        Err(TriggerCriterionError::EntityUnavailable)
    );
    let _ = std::fs::remove_dir_all(&game.world_root);
}

/// `PlayerRef::trigger_sheared_equipment`: "Shear Brilliance" wants wolf armor off a wolf.
#[test]
#[ignore = "daily"]
fn a_mods_shears_grant_shear_brilliance() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    game.options.dedicated = None;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(4.5, 64.0, 4.5)).unwrap());
    bind_local_player(&mut game, 1, UUID);
    game.world_root = std::env::temp_dir().join(format!(
        "horizon-sheared-trigger-world-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&game.world_root);
    game.build_registries();
    game.set_allow_commands(true);
    assert!(game.run_command("reload"));
    assert!(
        game.adv.tree.get(SHEARED).is_some(),
        "the built-in advancement"
    );
    game.world
        .chunks
        .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));
    let mut spawn = |kind: &str| {
        let site = super::creatures::SpawnSite::Finalizing(Reason::Command);
        let id = game.spawn_mob(kind, [6.5, 64.0, 6.5], true, site).unwrap();
        game.entity(id).unwrap()
    };
    let (cow, wolf) = (spawn("minecraft:cow"), spawn("minecraft:wolf"));
    let player = game.player(UUID).expect("the player's handle");
    let [armor, saddle] = ["minecraft:wolf_armor", "minecraft:saddle"]
        .map(|item| horizon_client::items::ItemStack::new(item, 1));
    for (stack, entity, granted) in [
        (&armor, cow, false),
        (&saddle, wolf, false),
        (&armor, wolf, true),
    ] {
        let fired = game.player_trigger_sheared_equipment(player, stack, entity);
        assert_eq!(fired, Ok(()));
        assert_eq!(game.adv.progress.has(SHEARED, "remove_wolf_armor"), granted);
    }
    let epoch = mod_api::WorldEpoch::new(wolf.epoch().get().wrapping_add(1));
    let stale = mod_api::EntityRef::new(epoch, wolf.id());
    assert_eq!(
        game.player_trigger_sheared_equipment(player, &armor, stale),
        Err(TriggerCriterionError::EntityUnavailable)
    );
    let _ = std::fs::remove_dir_all(&game.world_root);
}
