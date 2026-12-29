//! A use aimed beyond the world border (#20767): `MultiPlayerGameMode.useItemOn` answers FAIL
//! before it predicts or sends anything, and `Minecraft.startUseItem` returns at an entity
//! whose block is outside the border. Either way the click ends: nothing is sent, placed or
//! swung, and the other hand is not tried.
use super::tests::connect_menu_test;
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::{chunk::Chunk, items::ItemStack, motion::PlayerMotion};
use horizon_core::geometry::Vec3;
use horizon_protocol::connection::{ConnReader, ConnWriter};
use horizon_protocol::packets::play::{self, Clientbound as C, Serverbound as S};
use std::sync::Arc;

/// What the window sent since the last call, as play packets.
pub(super) fn sent(reader: &mut ConnReader) -> Vec<S> {
    reader
        .set_read_timeout(Some(std::time::Duration::from_millis(200)))
        .unwrap();
    let mut packets = Vec::new();
    while let Ok((id, body)) = reader.recv() {
        packets.extend(S::decode(id, &body).ok());
    }
    packets
}

/// The use packets among `packets`: (UseItemOn, UseItem, Interact).
fn uses(packets: &[S]) -> [usize; 3] {
    let count = |f: fn(&S) -> bool| packets.iter().filter(|p| f(p)).count();
    [
        count(|p| matches!(p, S::UseItemOn(_))),
        count(|p| matches!(p, S::UseItem(_))),
        count(|p| matches!(p, S::Interact(_))),
    ]
}

/// A survival window logged in to the overworld, standing at (0.5, 64, 0.5) facing south,
/// stone in its main hand and a torch in its off hand.
pub(super) fn scene(game: &mut crate::game::Game<'_>) -> (ConnReader, ConnWriter) {
    let (mut reader, writer) = connect_menu_test(game);
    game.handle_packet(C::Login(play::Login {
        player_id: 7,
        hardcore: false,
        levels: vec!["minecraft:overworld".into()],
        max_players: 20,
        chunk_radius: 8,
        simulation_distance: 8,
        reduced_debug_info: false,
        show_death_screen: true,
        limited_crafting: false,
        spawn: play::SpawnInfo {
            dimension_type: 0,
            dimension: "minecraft:overworld".into(),
            seed: 1,
            game_type: 0,
            previous_game_type: None,
            debug: false,
            flat: false,
            last_death: None,
            portal_cooldown: 0,
            sea_level: 63,
        },
        online_mode: false,
        enforces_secure_chat: false,
    }))
    .unwrap();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
    game.yaw = 0.0;
    game.pitch = 0.0;
    game.keys.clear();
    sent(&mut reader);
    (reader, writer)
}

fn hold(game: &mut crate::game::Game<'_>) {
    game.inventory[game.selected] = Some(ItemStack::new("minecraft:stone", 4));
    game.offhand = Some(ItemStack::new("minecraft:torch", 4));
}

/// Stone at (0, 64, 2) clicked on its top, with the border's south edge at z = 2 (the block
/// is outside) and then at z = 3 (inside): only the inside click sends UseItemOn and places.
#[test]
#[ignore = "daily"]
fn a_block_beyond_the_border_is_not_used() {
    with_client_game(|game| {
        let (mut reader, _server) = scene(game);
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        let air = game.res.facts().air;
        for (south_edge, inside) in [(2.0, false), (3.0, true)] {
            game.border.set_center([0.0, south_edge - 10.0]);
            game.border.set_size(20.0);
            game.world.set(0, 64, 2, stone).unwrap();
            game.world.set(0, 65, 2, air).unwrap();
            hold(game);
            game.forced_hit = Some(crate::game::Hit {
                pos: [0, 64, 2],
                face: [0, 1, 0],
                point: [0.5, 65.0, 2.5],
                inside: false,
            });
            game.tick_hit.set(None);
            let swings = game.swings_started;
            game.remote_use(mod_api::InteractionAttempt::Press);
            let packets = sent(&mut reader);
            let used = usize::from(inside);
            assert_eq!(uses(&packets), [used, 0, 0], "inside={inside}");
            assert_eq!(game.world.block(0, 65, 2) != air, inside, "inside={inside}");
            assert_eq!(game.swings_started - swings, u32::from(inside));
            assert_eq!(game.offhand.as_ref().unwrap().count, 4);
        }
    });
}

/// Shears on a pumpkin end the click with a swing (`PumpkinBlock.useItemOn` is SUCCESS on the
/// client too), so nothing follows; on stone the item's own use does, then the empty off hand's.
#[test]
#[ignore = "daily"]
fn shears_on_a_pumpkin_swing_and_end_the_click() {
    with_client_game(|game| {
        let (mut reader, _server) = scene(game);
        let registry = game.pack.assets.registry;
        for (block, sent_uses, swung) in [
            ("minecraft:pumpkin", [1, 0, 0], 1),
            ("minecraft:stone", [2, 1, 0], 0),
        ] {
            game.world
                .set(0, 64, 2, registry.default_state(block).unwrap())
                .unwrap();
            game.inventory[game.selected] = Some(ItemStack::new("minecraft:shears", 1));
            game.offhand = None;
            game.forced_hit = Some(crate::game::Hit {
                pos: [0, 64, 2],
                face: [0, 1, 0],
                point: [0.5, 65.0, 2.5],
                inside: false,
            });
            game.tick_hit.set(None);
            let swings = game.swings_started;
            game.remote_use(mod_api::InteractionAttempt::Press);
            assert_eq!(uses(&sent(&mut reader)), sent_uses, "{block}");
            assert_eq!(game.swings_started - swings, swung, "{block}");
        }
    });
}

/// A zombie two blocks south, its feet at z = 2.5: with the border's south edge at z = 2
/// the click ends before Interact (no item use, no off-hand turn); at z = 3 it is sent.
#[test]
#[ignore = "daily"]
fn an_entity_beyond_the_border_is_not_used() {
    with_client_game(|game| {
        let (mut reader, _server) = scene(game);
        let kind = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        for (south_edge, inside) in [(2.0, false), (3.0, true)] {
            game.border.set_center([0.0, south_edge - 10.0]);
            game.border.set_size(20.0);
            game.mobs.clear();
            game.mobs.push(horizon_client::mobs::Mob::new(
                42,
                kind.clone(),
                Vec3::new(0.5, 64.0, 2.5),
                0.0,
            ));
            game.tick_mob = None;
            game.forced_hit = None;
            game.tick_hit.set(None);
            // Paper: the zombie takes nothing from either hand, so a sent Interact passes on
            // to each hand's UseItem.
            game.inventory[game.selected] = Some(ItemStack::new("minecraft:paper", 1));
            game.offhand = None;
            game.remote_use(mod_api::InteractionAttempt::Press);
            let packets = sent(&mut reader);
            let [_, items, interacts] = uses(&packets);
            assert_eq!(interacts > 0, inside, "inside={inside}");
            assert_eq!(items > 0, inside, "inside={inside}");
        }
    });
}

/// `Player.interactOn` on this client: a mod hears the click on another player and ends it there,
/// after Interact has gone out.
#[test]
#[ignore = "daily"]
fn a_mod_ends_a_click_on_another_player() {
    use mod_api::{EntityInteractEvent, Hooks, HostSide, InteractionResult};
    #[derive(Default)]
    struct Greet;
    #[mod_api::horizon_mod]
    impl Hooks for Greet {
        fn entity_interact(
            &self,
            _: HostSide<'_>,
            event: &mut EntityInteractEvent<'_>,
        ) -> Option<InteractionResult> {
            (event.kind == "minecraft:player" && event.entity == 66)
                .then_some(InteractionResult::Success)
        }
    }
    let greet = mod_api::ModEntry::new("greet", Box::new(Greet));
    mod_platform::testing::with_mods(vec![greet].into(), || {
        with_client_game(|game| {
            let (mut reader, _server) = scene(game);
            let remote = game.remote.as_mut().unwrap();
            remote.level_players.insert(66, 789);
            let kind = remote.player_type.as_ref().unwrap().clone();
            let at = Vec3::new(0.5, 64.0, 2.5);
            game.mobs
                .push(horizon_client::mobs::Mob::new(66, kind, at, 0.0));
            hold(game);
            game.tick_mob = None;
            game.tick_hit.set(None);
            let swings = game.swings_started;
            game.remote_use(mod_api::InteractionAttempt::Press);
            assert_eq!(uses(&sent(&mut reader)), [0, 0, 1]);
            assert_eq!(game.swings_started - swings, 1);
        });
    });
}
