//! `SpreadPlayersCommand.getNumberOfTeams` and `setPlayerPositions` key every
//! `Player` by `getTeam()`: a server's other players count by their team as
//! the player running the command does (#20669).
use super::*;
use crate::game::native_machines::tests::server_game;

#[test]
#[ignore = "daily"]
fn respect_teams_spreads_a_guest_with_its_team() {
    let mut game = server_game();
    game.build_registries();
    game.set_allow_commands(true);
    let _rx = crate::game::lan::world_spawn_sync_tests::host_for(&mut game);
    // Nobody plays on the server's own side, so two guests share the team.
    let (sender, _second_rx) = std::sync::mpsc::channel();
    let second = horizon_client::lan::guest::Guest::new(
        horizon_client::lan::Joined {
            conn: 2,
            uuid: 2,
            name: "Second".into(),
            properties: Vec::new(),
            info: horizon_protocol::packets::configuration::ClientInformation::new(2),
            brand: String::new(),
            sender: horizon_client::lan::PlayerSender::new(sender, Default::default()),
            latency: Default::default(),
            address: "127.0.0.1:2".parse().unwrap(),
            expected: false,
        },
        game.next_entity as i32 + 1,
        [8.5, 80.0, 8.5],
        2,
    );
    game.next_entity += 1;
    let guests = &mut game.lan.as_mut().unwrap().hub.guests;
    guests.push(second);
    for i in 0..2 {
        guests.update(i, |guest| {
            guest.placed = true;
            guest.dimension = "minecraft:overworld".into();
        });
    }
    for command in [
        "forceload add 0 0",
        "fill 0 63 0 15 63 15 stone",
        "team add red",
        "team join red @a",
    ] {
        assert!(game.run_command(command), "{command}");
    }
    game.chat_capture = Some(Vec::new());
    assert!(game.run_command("spreadplayers 8 8 0 2 true @a"));
    let lines = game.chat_capture.take().unwrap();
    let line = lines
        .iter()
        .find(|l| l.translation_key() == Some("commands.spreadplayers.success.teams"))
        .unwrap_or_else(|| panic!("no spreadplayers reply in {lines:?}"));
    // Both guests are on red: one team, one position.
    // `Component.translatable`'s int argument stays a number.
    assert_eq!(line.component()["with"][0], 1, "{}", line.component());
    let first = game.target_position(Target::Guest(1)).unwrap();
    let second = game.target_position(Target::Guest(2)).unwrap();
    assert_eq!([first[0], first[2]], [second[0], second[2]]);
}
