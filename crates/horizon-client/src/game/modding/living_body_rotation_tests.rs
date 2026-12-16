#![cfg(test)]
//! `LivingRef::set_body_rotation` (`living_set_body_rotation`): `LivingEntity.setYBodyRot`, the
//! body yaw alone, as Wither Spawn Animation turns the wither it spawns.
use crate::game::game_tests::tests::server_game;
use horizon_client::{chunk::Chunk, mobs::spawn_rules::Reason};

#[test]
#[ignore = "daily"]
fn a_mod_turns_a_mobs_body_and_nothing_else() {
    let mut resources = None;
    let mut game = server_game(&mut resources);
    game.world
        .chunks
        .insert((0, 0), std::sync::Arc::new(Chunk::empty(0, 0)));
    let site = super::creatures::SpawnSite::Finalizing(Reason::Command);
    let id = game
        .spawn_mob("minecraft:wither", [6.5, 64.0, 6.5], true, site)
        .unwrap();
    let wither = game.living(game.entity(id).unwrap()).unwrap();
    let read = |game: &super::Game<'_>| {
        let m = game.mobs.iter().find(|m| m.id == id).unwrap();
        (m.body_yaw, m.previous_body_yaw, m.head_yaw, m.yaw)
    };
    let (_, previous, head, yaw) = read(&game);
    // WitherAltarEntity: `wither.yBodyRot = this.getYRot()`; any angle is kept as given.
    assert!(game.living_set_body_rotation(wither, 270.0));
    assert_eq!(read(&game), (270.0, previous, head, yaw));
    assert_eq!(game.entity_body_yaw(wither.entity()), Some(270.0));
    assert!(!game.living_set_body_rotation(wither, f32::NAN));
    assert_eq!(read(&game).0, 270.0, "a refused value changes nothing");
    let stale = mod_api::EntityRef::new(
        mod_api::WorldEpoch::new(wither.entity().epoch().get().wrapping_add(1)),
        wither.entity().id(),
    );
    assert!(
        game.living(stale)
            .is_none_or(|stale| !game.living_set_body_rotation(stale, 0.0))
    );
}
