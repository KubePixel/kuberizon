//! An agent click right after horizon-ctl's `tp` (a client-side move): the server must hear the
//! new position before the click, or it checks reach from the old one and puts the predicted
//! block back (a block placed straight after `tp` went back to air).
use super::border_use_tests::{scene, sent};
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::held::Source;
use horizon_core::geometry::Vec3;
use horizon_protocol::packets::play::Serverbound as S;
use winit::event::MouseButton;

/// The y of the first position packet in `packets` and whether it came before the first use.
fn move_before_use(packets: &[S]) -> (Option<f64>, bool) {
    let moved = packets
        .iter()
        .position(|p| matches!(p, S::MovePlayerPos(_) | S::MovePlayerPosRot(_)));
    let used = packets
        .iter()
        .position(|p| matches!(p, S::UseItemOn(_) | S::UseItem(_)));
    let y = moved.map(|i| match &packets[i] {
        S::MovePlayerPos(m) => m.y,
        S::MovePlayerPosRot(m) => m.y,
        _ => unreachable!(),
    });
    (y, moved.is_some() && used.is_none_or(|u| moved < Some(u)))
}

#[test]
#[ignore = "daily"]
fn an_agent_click_after_a_client_move_sends_the_position_first() {
    with_client_game(|game| {
        let (mut reader, _server) = scene(game);
        game.player.as_mut().unwrap().position = Vec3::new(0.5, 80.0, 0.5);
        game.mouse_mapping(MouseButton::Right, true, Source::Agent)
            .unwrap();
        game.mouse_mapping(MouseButton::Right, false, Source::Agent)
            .unwrap();
        assert_eq!(move_before_use(&sent(&mut reader)), (Some(80.0), true));
        // Moved again in the same tick (a mod's answer to the click): the server takes one position a
        // tick, so that one goes out with the next.
        game.player.as_mut().unwrap().position = Vec3::new(0.5, 81.0, 0.5);
        game.remote_send_state(0);
        assert_eq!(move_before_use(&sent(&mut reader)).0, None);
        game.remote_send_state(0);
        assert_eq!(move_before_use(&sent(&mut reader)).0, Some(81.0));
        // A player's own click sends nothing extra: its move goes out at the end of the tick.
        game.player.as_mut().unwrap().position = Vec3::new(0.5, 90.0, 0.5);
        game.mouse_mapping(MouseButton::Right, true, Source::Keyboard)
            .unwrap();
        game.mouse_mapping(MouseButton::Right, false, Source::Keyboard)
            .unwrap();
        assert_eq!(move_before_use(&sent(&mut reader)).0, None);
    });
}
