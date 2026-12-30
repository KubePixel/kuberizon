//! `set_local_rotation`: a client mod turns the local player's view; the look goes out in the
//! tick's own player sync, one move packet with vanilla's clamp, never a packet of the call's own.
use crate::game::native_client_session::tests::logged_client;
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::motion::PlayerMotion;
use horizon_core::geometry::Vec3;
use horizon_protocol::connection::Connection;
use horizon_protocol::packets::play::Serverbound as S;
use mod_api::LocalRotationError;

/// The server's side of the handshake up to play, as `client_targeting`'s test drives it.
pub(super) fn finish_login(server: &mut Connection) {
    use horizon_protocol::packets::{Empty, configuration as cfg, login};
    server.recv().unwrap(); // Intention.
    server.recv().unwrap(); // Hello.
    server
        .send(
            &login::Clientbound::LoginFinished(login::LoginFinished {
                profile: login::GameProfile {
                    uuid: 42,
                    name: "SessionReadTest".into(),
                    properties: vec![],
                },
                session: 1,
            })
            .encode(),
        )
        .unwrap();
    server.recv().unwrap(); // Login acknowledged.
    server.recv().unwrap(); // Brand.
    server.recv().unwrap(); // Client information.
    server
        .send(&cfg::Clientbound::FinishConfiguration(Empty).encode())
        .unwrap();
    server.recv().unwrap(); // Finish configuration.
}

/// `LocalPlayer.setPos`: the player stands there at once, the frame eases from where it was, and
/// the tick's own sync tells the server.
#[test]
#[ignore = "daily"]
fn a_mod_puts_the_local_player_on_a_seat_and_the_tick_sends_it() {
    mod_platform::testing::with_mods(Vec::new().into(), || {
        with_client_game(|game| {
            assert!(!game.set_local_position([0.0; 3]), "no world");
            let mut server = Connection::local(logged_client(game));
            finish_login(&mut server);
            game.title = None;
            let start = Vec3::new(0.5, 64.0, 0.5);
            let mut player = PlayerMotion::new(game.motion, start).unwrap();
            player.velocity = Vec3::new(0.0, -0.0784, 0.0);
            game.player = Some(player);
            game.previous_position = start;
            game.remote_send_state(0);
            for bad in [f64::NAN, f64::INFINITY] {
                assert!(!game.set_local_position([0.5, bad, 0.5]));
            }
            // The seat of a stair facing north: 0.4 behind its middle.
            assert!(game.set_local_position([2.5, 64.5, 3.9]));
            let player = game.player.as_ref().unwrap();
            assert_eq!(player.position, Vec3::new(2.5, 64.5, 3.9));
            assert_eq!(player.velocity, Vec3::new(0.0, -0.0784, 0.0));
            assert_eq!(game.previous_position, start);
            game.send(S::Punch(horizon_protocol::packets::Empty));
            game.remote_send_state(0);
            game.send(S::Punch(horizon_protocol::packets::Empty));
            let (mut fences, mut sent) = (0, Vec::new());
            while fences < 2 {
                let (id, payload) = server.recv().unwrap();
                match S::decode(id, &payload).unwrap() {
                    S::Punch(_) => fences += 1,
                    S::MovePlayerPos(p) => sent.push((fences, [p.x, p.y, p.z])),
                    S::MovePlayerPosRot(p) => sent.push((fences, [p.x, p.y, p.z])),
                    _ => {}
                }
            }
            // The first is the join's own sync, the second this one's: none from the call itself.
            assert_eq!(sent, [(0, [0.5, 64.0, 0.5]), (1, [2.5, 64.5, 3.9])]);
        });
    });
}

struct AimedUse;
#[mod_api::__subscriptions]
impl mod_api::Hooks for AimedUse {
    fn use_item_rotation(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::UseItemRotationEvent,
    ) {
        assert_eq!((event.yaw, event.pitch), (30.0, 10.0), "the body's look");
        match event.hand {
            mod_api::Hand::Main => (event.yaw, event.pitch) = (-45.0, -20.0),
            mod_api::Hand::Off => event.pitch = f32::NAN,
        }
    }
}

/// `new ServerboundUseItemPacket(hand, sequence, yRot, xRot)`: a mod changes the two angles, and
/// the body stays as it was.
#[test]
#[ignore = "daily"]
fn a_mod_aims_the_used_item_apart_from_the_body() {
    let mods = vec![mod_api::ModEntry::new("aimed_use", Box::new(AimedUse))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let mut server = Connection::local(logged_client(game));
            finish_login(&mut server);
            game.title = None;
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
            (game.yaw, game.pitch) = (30.0, 10.0);
            let pearl = || {
                Some(horizon_client::items::ItemStack::new(
                    "minecraft:ender_pearl",
                    1,
                ))
            };
            game.inventory[game.selected] = pearl();
            game.offhand = pearl();
            for (hand, sent) in [
                (horizon_client::first_person::Hand::Main, [-45.0, -20.0]),
                (horizon_client::first_person::Hand::Off, [30.0, 10.0]),
            ] {
                game.remote_use_item(hand);
                let look = loop {
                    let (id, payload) = server.recv().unwrap();
                    if let S::UseItem(p) = S::decode(id, &payload).unwrap() {
                        break [p.yaw, p.pitch];
                    }
                };
                assert_eq!(look, sent, "{hand:?}");
                assert_eq!((game.yaw, game.pitch), (30.0, 10.0));
            }
        });
    });
}

/// The move packets the client sent before a fence, as (kind, yaw, pitch).
fn sent_moves(
    game: &crate::game::Game<'_>,
    server: &mut Connection,
) -> Vec<(&'static str, f32, f32)> {
    game.send(S::Punch(horizon_protocol::packets::Empty));
    let mut moves = Vec::new();
    loop {
        let (id, payload) = server.recv().unwrap();
        match S::decode(id, &payload).unwrap() {
            S::MovePlayerPosRot(p) => moves.push(("pos_rot", p.yaw, p.pitch)),
            S::MovePlayerRot(p) => moves.push(("rot", p.yaw, p.pitch)),
            S::MovePlayerPos(_) => moves.push(("pos", f32::NAN, f32::NAN)),
            S::MovePlayerStatus(_) => moves.push(("status", f32::NAN, f32::NAN)),
            S::Punch(_) => return moves,
            _ => {}
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_set_look_is_clamped_and_sent_once_by_the_tick() {
    mod_platform::testing::with_mods(Vec::new().into(), || {
        with_client_game(|game| {
            assert_eq!(
                game.set_local_rotation(10.0, 5.0),
                Err(LocalRotationError::NoWorld)
            );
            let mut server = Connection::local(logged_client(game));
            server
                .reader
                .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                .unwrap();
            finish_login(&mut server);
            game.title = None;
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
            // The baseline: the first sync sends the position.
            game.remote_send_state(0);
            sent_moves(game, &mut server);

            // Yaw stays unwrapped, pitch is clamped; the call itself sends nothing.
            assert_eq!(game.set_local_rotation(450.0, 120.0), Ok(()));
            assert_eq!((game.yaw, game.pitch), (450.0, 90.0));
            assert!(sent_moves(game, &mut server).is_empty());
            // The last tick's angles come along, or stay to turn from.
            let old = game.rope_rot_old;
            assert_eq!(game.set_local_rotation(440.0, 80.0), Ok(()));
            assert_eq!(game.rope_rot_old, (old.0 - 10.0, old.1 - 10.0));
            assert_eq!(game.ease_local_rotation(450.0, 120.0), Ok(()));
            assert_eq!((game.yaw, game.pitch), (450.0, 90.0));
            assert_eq!(game.rope_rot_old, (old.0 - 10.0, old.1 - 10.0));
            assert_eq!(
                game.ease_local_rotation(0.0, f32::NAN),
                Err(LocalRotationError::NotFinite)
            );
            for (yaw, pitch) in [
                (f32::NAN, 0.0),
                (0.0, f32::INFINITY),
                (f32::NEG_INFINITY, 0.0),
            ] {
                assert_eq!(
                    game.set_local_rotation(yaw, pitch),
                    Err(LocalRotationError::NotFinite)
                );
                assert_eq!((game.yaw, game.pitch), (450.0, 90.0), "unchanged");
            }
            game.remote_send_state(0);
            assert_eq!(sent_moves(game, &mut server), [("rot", 450.0, 90.0)]);

            // Two calls in one tick: one packet, the last values.
            game.set_local_rotation(30.0, -10.0).unwrap();
            game.set_local_rotation(-200.0, 45.0).unwrap();
            game.remote_send_state(0);
            assert_eq!(sent_moves(game, &mut server), [("rot", -200.0, 45.0)]);
            game.remote_send_state(0);
            assert!(sent_moves(game, &mut server).is_empty(), "nothing new");

            // Riding: the passenger's rotation-only packet.
            game.riding = Some(99);
            game.set_local_rotation(12.0, 3.0).unwrap();
            game.remote_send_state(0);
            assert_eq!(sent_moves(game, &mut server), [("rot", 12.0, 3.0)]);
            game.riding = None;

            // `send_local_rotation`: the look goes out before the tick's sync, which still follows.
            game.set_local_rotation(77.0, 7.0).unwrap();
            assert!(game.send_local_rotation());
            assert_eq!(sent_moves(game, &mut server), [("rot", 77.0, 7.0)]);
            game.remote_send_state(0);
            assert_eq!(sent_moves(game, &mut server), [("rot", 77.0, 7.0)]);

            game.remote.as_mut().unwrap().logged_in = false;
            assert!(!game.send_local_rotation());
            assert_eq!(
                game.set_local_rotation(0.0, 0.0),
                Err(LocalRotationError::NoWorld)
            );
        });
    });
}
