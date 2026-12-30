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
        // `getTicksFrozen` is synced: a client reads every copy it holds.
        for (id, ticks) in [(66, 141), (67, 7)] {
            let copy = game.mobs.iter_mut().find(|m| m.id == id).unwrap();
            copy.ticks_frozen = ticks;
            let entity = EntitiesHost::entity(&*game, id).unwrap();
            assert_eq!(game.entity_ticks_frozen(entity), Some(ticks));
        }
        // A mob that is not a player has no skin.
        let zombie = EntitiesHost::entity(&*game, 67).unwrap();
        assert_eq!(
            ClientRenderClientHost::player_skin_sprite(&*game, zombie),
            None
        );
    });
}

/// A mannequin wears what its profile names itself (`PlayerSkin.with(ResolvableProfile.skinPatch)`):
/// body, cape and model, and loses them with the profile.
#[test]
#[ignore = "daily"]
fn a_mannequin_wears_its_profiles_own_textures() {
    with_client_game(|game| {
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "skin-sprite").unwrap();
        let rect = horizon_client::hud::Rect {
            u0: 0.0,
            v0: 0.0,
            u1: 1.0,
            v1: 1.0,
            w: 64,
            h: 64,
        };
        for sprite in ["entity/statue/body", "entity/statue/cape"] {
            game.gui.atlas.sprites.insert(sprite.into(), rect);
        }
        let kind = game
            .res
            .mob_types()
            .get("minecraft:mannequin")
            .unwrap()
            .clone();
        game.mobs.push(Mob::new(67, kind, Vec3::ZERO, 0.0));
        let look = |game: &mut super::Game<'_>| {
            game.update_remote_skins_body();
            let m = game.mobs.iter().find(|m| m.id == 67).unwrap();
            (m.skin.clone(), m.cape.clone(), m.slim)
        };
        assert_eq!(look(game), (None, None, false));
        let profile = game
            .mobs
            .last_mut()
            .unwrap()
            .profile
            .get_or_insert_default();
        profile.body = Some("minecraft:entity/statue/body".into());
        profile.cape = Some("entity/statue/cape".into());
        profile.slim = Some(true);
        let body = Some("entity/statue/body".to_owned());
        let cape = Some("entity/statue/cape".to_owned());
        assert_eq!(look(game), (body, cape, true));
        game.mobs.last_mut().unwrap().profile = Some(Default::default());
        assert_eq!(look(game), (None, None, false));
        // F1, and the chat in place of the player list: the skins are resolved all the same.
        game.title = None;
        game.player =
            Some(horizon_client::motion::PlayerMotion::new(game.motion, Vec3::ZERO).unwrap());
        game.remote.as_mut().unwrap().level_load.finish();
        for (hidden, screen) in [
            (true, crate::game::Screen::Playing),
            (false, crate::game::Screen::Chat),
        ] {
            let mob = game.mobs.last_mut().unwrap();
            mob.profile.as_mut().unwrap().cape = Some("entity/statue/cape".into());
            mob.cape = None;
            game.ui.hide_gui = hidden;
            game.screen = screen;
            game.hud_layers([1280, 720]);
            let cape = game.mobs.last().unwrap().cape.as_deref();
            assert_eq!(cape, Some("entity/statue/cape"), "hidden: {hidden}");
        }
    });
}
