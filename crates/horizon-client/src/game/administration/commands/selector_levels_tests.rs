//! Selectors over several loaded levels: which players and entities each reaches, against
//! `EntitySelector.findEntities` and `findPlayers`.
use super::execute::Source;
use super::{Dim, Game, Target};
use horizon_client::chunk::Chunk;
use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
use horizon_protocol::packets::configuration::ClientInformation;
use std::sync::{Arc, atomic::AtomicI32, mpsc};

const NETHER: Target = Target::Guest(2);
const OVERWORLD: Target = Target::Guest(3);

/// A dedicated server with the three levels open and nobody in them.
fn with_levels(test: impl FnOnce(&mut Game<'_>)) {
    crate::game::native_entity_refs::tests::with_game(|game| {
        game.options.dedicated = Some(Vec::new());
        game.build_registries();
        game.set_allow_commands(true);
        for level in [Dim::End, Dim::Nether, Dim::Overworld] {
            game.enter_command_level(level);
            let chunk = Arc::new(Chunk::empty(0, 0));
            game.world.chunks.insert((0, 0), chunk);
        }
        test(game);
    });
}
fn host(game: &mut Game<'_>) {
    game.lan_host(
        crate::game::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            announce: false,
            ..NetConfig::loopback(0, "levels".into(), 2)
        },
        HubConfig {
            default_game_mode: 0,
            guest_commands: true,
            force_game_mode: false,
            hardcore: false,
            view_distance: 2,
            simulation_distance: 2,
            dimension: "minecraft:overworld".into(),
            allow_flight: false,
            seed: 0,
            max_players: 3,
            integrated: false,
            levels: Default::default(),
            level_seeds: Default::default(),
        },
    )
    .unwrap();
}
/// A player who stands in `dimension` at `x` 100 0.
fn join(game: &mut Game<'_>, conn: u32, name: &str, dimension: Dim, x: f64) {
    let (tx, _rx) = mpsc::channel();
    let mut guest = Guest::new(
        Joined {
            conn,
            uuid: horizon_protocol::crypto::offline_uuid(name),
            name: name.into(),
            properties: Vec::new(),
            info: ClientInformation::new(2),
            brand: "test".into(),
            sender: PlayerSender::new(tx, Arc::default()),
            latency: Arc::new(AtomicI32::new(0)),
            address: "127.0.0.1:25565".parse().unwrap(),
            expected: false,
        },
        30 + conn as i32,
        [x, 100.0, 0.0],
        2,
    );
    guest.dimension = dimension.id().into();
    guest.placed = true;
    guest.loaded = true;
    game.lan.as_mut().unwrap().hub.guests.push(guest);
}
/// What `selector` finds for a source at 0 100 0 of `dimension`.
fn found(
    game: &mut Game<'_>,
    selector: &str,
    dimension: Dim,
    entity: Option<Target>,
) -> Vec<Target> {
    use horizon_client::command::{Reader, selector::parse};
    let mut reader = Reader::new(selector);
    let selector = parse(&mut reader, &game.ui.registries, true).unwrap();
    let source = Source {
        entity,
        pos: [0.0, 100.0, 0.0],
        dimension,
        level: Some(dimension),
        ..game.server_source()
    };
    game.with_source(source, |g| g.select(&selector))
}

/// One player in the Nether, who joined first, and one in the Overworld, further from the source.
#[test]
#[ignore = "daily"]
fn players_are_found_in_the_levels_vanilla_looks_in() {
    with_levels(|game| {
        host(game);
        join(game, 2, "Nether", Dim::Nether, 1.0);
        join(game, 3, "Over", Dim::Overworld, 9.0);
        assert!(game.run_command("tag Nether add t"));
        for level in [Dim::Overworld, Dim::Nether] {
            let here = if level == Dim::Nether { NETHER } else { OVERWORLD };
            // `findPlayers`: the player list in join order; a position keeps it to the
            // source's level (`isWorldLimited`); `@p` sorts by distance alone.
            for (selector, want) in [
                ("@a", vec![NETHER, OVERWORLD]),
                ("@a[tag=t]", vec![NETHER]),
                ("@a[tag=!t]", vec![OVERWORLD]),
                ("@p", vec![NETHER]),
                ("@a[x=0]", vec![here]),
                ("@a[distance=..99]", vec![here]),
                ("@p[distance=..99]", vec![here]),
                ("@s", vec![]),
                // `type=player` leaves the entities out (`setIncludesEntities(false)`).
                ("@e[type=player]", vec![NETHER, OVERWORLD]),
                // `findEntities`: level by level, the Overworld first (`getAllLevels`).
                ("@e", vec![OVERWORLD, NETHER]),
                ("@e[tag=!u]", vec![OVERWORLD, NETHER]),
                ("@e[x=0]", vec![here]),
                ("@e[type=player,x=0]", vec![here]),
                ("@n[type=player]", vec![NETHER]),
            ] {
                let got = found(game, selector, level, None);
                assert_eq!(got, want, "{selector} from {}", level.id());
            }
            // `@s` is the source's entity in whatever level it is.
            for player in [NETHER, OVERWORLD] {
                assert_eq!(found(game, "@s", level, Some(player)), [player]);
                assert_eq!(found(game, "@s[type=player]", level, Some(player)), [player]);
                assert_eq!(found(game, "@s[type=pig]", level, Some(player)), []);
            }
            assert_eq!(found(game, "@s[tag=t]", level, Some(NETHER)), [NETHER]);
            assert_eq!(found(game, "@s[tag=t]", level, Some(OVERWORLD)), []);
        }
    });
}

/// `@e` reaches the entities of every loaded level, and a level that has none is not put in
/// place for it.
#[test]
#[ignore = "daily"]
fn entities_are_found_in_every_level_that_has_any() {
    with_levels(|game| {
        for (level, tag) in [(Dim::End, "end"), (Dim::Overworld, "over")] {
            game.enter_level(level).unwrap();
            game.summon_with_nbt(
                "minecraft:marker",
                [0.5, 100.0, 0.5],
                &format!("{{Tags:[\"{tag}\"]}}"),
            )
            .unwrap();
        }
        for level in [Dim::Overworld, Dim::Nether, Dim::End] {
            for (selector, count) in [
                ("@e[type=marker]", 2),
                ("@e[tag=end]", 1),
                ("@e[tag=over]", 1),
                ("@e[type=marker,sort=nearest]", 2),
                ("@e[type=marker,x=0]", usize::from(level != Dim::Nether)),
            ] {
                let got = found(game, selector, level, None);
                assert_eq!(got.len(), count, "{selector} from {}", level.id());
            }
        }
    });
}
