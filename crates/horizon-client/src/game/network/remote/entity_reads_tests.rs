#![cfg(test)]
//! What a client reads of the entities its server shows, from the packets that brought them.
use crate::game::{Game, native_entity_refs::tests::with_client_game};
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::play::{self, Clientbound as C};

/// This client's own player, by its entity id.
const ME: i32 = 42;

fn joined(test: impl FnOnce(&mut Game<'_>)) {
    with_client_game(|game| {
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "reader").unwrap();
        let remote = game.remote.as_mut().unwrap();
        remote.logged_in = true;
        remote.entity_id = ME;
        game.player =
            Some(horizon_client::motion::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        test(game);
    });
}

fn add(game: &mut Game<'_>, id: i32, kind: &str, data: i32) {
    let kinds = &game.remote.as_ref().unwrap().builtin["minecraft:entity_type"];
    let kind = kinds.id(kind).unwrap();
    game.handle_packet(C::AddEntity(play::AddEntity {
        id,
        uuid: id as u128,
        kind,
        position: [f64::from(id), 64.0, 0.0],
        velocity: [0.0; 3],
        pitch: 0,
        yaw: 0,
        head_yaw: 0,
        data,
    }))
    .unwrap();
}

/// `EndCrystal.time`: under 100000 when it appears, one more each client tick.
#[test]
#[ignore = "daily"]
fn a_client_reads_an_end_crystals_time() {
    joined(|game| {
        add(game, 50, "minecraft:end_crystal", 0);
        add(game, 51, "minecraft:pig", 0);
        let crystal = game.entity(50).unwrap();
        let start = crystal.end_crystal_time(game).unwrap();
        assert!((0..100_000).contains(&start));
        for _ in 0..3 {
            game.tick_remote_projectiles(|_, at| at);
        }
        assert_eq!(crystal.end_crystal_time(game), Some(start + 3));
        assert_eq!(game.entity(51).unwrap().end_crystal_time(game), None);
    });
}
