//! `player_skin_sprite`: another player's skin as an atlas sprite, for a mod drawing that
//! player's model itself.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::mobs::Mob;
use horizon_core::geometry::Vec3;
use mod_api::prelude::{ClientRenderClientHost, EntitiesHost};

#[test]
#[ignore = "daily"]
fn a_mod_reads_another_players_skin_sprite() {
    with_client_game(|game| {
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "skin-sprite").unwrap();
        let remote = game.remote.as_mut().unwrap();
        remote.logged_in = true;
        remote.entity_id = 42;
        remote.level_players.insert(66, 789);
        for (id, kind) in [(66, "minecraft:player"), (67, "minecraft:zombie")] {
            remote.entities.insert(
                id,
                super::Tracked {
                    kind: kind.into(),
                    position: [0.0; 3],
                    codec_base: [0.0; 3],
                    silent: false,
                    on_fire: false,
                    vehicle: None,
                    owner: None,
                    general: None,
                },
            );
        }
        let player = game.res.player_type().clone().unwrap();
        let mut other = Mob::new(66, player, Vec3::ZERO, 0.0);
        other.skin = Some("entity/player/slim/alex".into());
        other.slim = true;
        game.mobs.push(other);
        let zombie = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        game.mobs.push(Mob::new(67, zombie, Vec3::ZERO, 0.0));
        let entity = EntitiesHost::entity(&*game, 66).unwrap();
        assert_eq!(
            ClientRenderClientHost::player_skin_sprite(&*game, entity),
            Some(("entity/player/slim/alex", true))
        );
        // A mob that is not a player has no skin.
        let zombie = EntitiesHost::entity(&*game, 67).unwrap();
        assert_eq!(
            ClientRenderClientHost::player_skin_sprite(&*game, zombie),
            None
        );
    });
}
