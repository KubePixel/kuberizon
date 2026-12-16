//! `minecart_rail_state`: a mod answers the block a minecart's rail logic reads, so a cart
//! follows a rail the level does not hold (Underlay's overlay rails).
use crate::game::Game;
use horizon_client::chunk::Chunk;
use mod_api::ModEntry;
use std::sync::Arc;

/// An east-west rail at 3 64 0, seen by carts only.
struct Overlay;

#[mod_api::__subscriptions]
impl mod_api::Hooks for Overlay {
    fn minecart_rail_state(
        &self,
        host: &dyn mod_api::Host,
        event: &mut mod_api::MinecartRailStateEvent<'_>,
    ) {
        assert!(event.cart.position(host).is_some(), "the cart reads");
        if event.pos == [3, 64, 0] {
            *event.state = host
                .block_state_id("minecraft:rail[shape=east_west]")
                .unwrap();
        }
    }
}

/// The rail a cart and a cartless read find at 3 64 0, which holds air.
fn reads(game: &mut Game<'_>) -> (Option<String>, Option<String>) {
    game.options.dedicated = Some(Vec::new());
    game.build_registries();
    game.set_allow_commands(true);
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    assert!(game.run_command("summon minecraft:minecart 0.5 64 0.5"));
    let cart = game.carts[0].id;
    let seen = game.rail(Some(cart), 3, 64, 0);
    let seen = seen.map(|rail| format!("{} {:?}", rail.name, rail.shape));
    let level = game.rail(None, 3, 64, 0);
    (
        seen,
        level.map(|rail| format!("{} {:?}", rail.name, rail.shape)),
    )
}

#[test]
#[ignore = "daily"]
fn a_mod_shows_a_cart_a_rail_the_level_does_not_hold() {
    let mut vanilla = (None, None);
    crate::game::native_entity_refs::tests::with_game(|game| vanilla = reads(game));
    assert_eq!(vanilla, (None, None));
    let mut seen = (None, None);
    let mods = vec![ModEntry::new("overlay", Box::new(Overlay))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_game(|game| seen = reads(game))
    });
    assert_eq!(seen.0.as_deref(), Some("minecraft:rail EastWest"));
    assert_eq!(seen.1, None, "a read without a cart is the level's");
}

/// North-south rails at x 0, y 64, z 0..16, seen by carts only.
struct Track;

#[mod_api::__subscriptions]
impl mod_api::Hooks for Track {
    fn minecart_rail_state(
        &self,
        host: &dyn mod_api::Host,
        event: &mut mod_api::MinecartRailStateEvent<'_>,
    ) {
        let [x, y, z] = event.pos;
        if x == 0 && y == 64 && (0..16).contains(&z) {
            *event.state = host.block_state_id("minecraft:rail").unwrap();
        }
    }
}

/// Where a cart pushed north-south at 0.4 a tick from 0.5 64.0625 0.5 is after 10 ticks of
/// `tick_carts`, with real rails at x 0, y 64, z 0..16 or (`laid` false) on air.
fn roll(game: &mut Game<'_>, laid: bool) -> [f64; 3] {
    game.options.dedicated = Some(Vec::new());
    game.build_registries();
    game.set_allow_commands(true);
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.block_ticks
        .add_empty_chunk(horizon_core::position::ChunkPos::new(0, 0))
        .unwrap();
    assert!(game.run_command("forceload add 0 0"));
    if laid {
        let rail = game
            .pack
            .assets
            .registry
            .default_state("minecraft:rail")
            .unwrap();
        for z in 0..16 {
            game.world.set(0, 64, z, rail).unwrap();
        }
    }
    let mut cart = crate::game::minecarts::Minecart::new(
        900,
        crate::game::minecarts::CartKind::Rideable,
        horizon_core::geometry::Vec3::new(0.5, 64.0625, 0.5),
    );
    cart.velocity = horizon_core::geometry::Vec3::new(0.0, 0.0, 0.4);
    cart.first_tick = false;
    game.carts.push(cart);
    for _ in 0..10 {
        game.tick_carts();
    }
    let p = game.carts[0].position;
    [p.x, p.y, p.z]
}

/// A ticking cart (held out of the level for its tick) is told: over rails a mod answers on air
/// it rolls as over the level's own rails, `OldMinecartBehavior` keeping 0.96 of its speed a
/// tick: z = 0.5 + 0.4 (1 - 0.96^10) / 0.04.
#[test]
#[ignore = "daily"]
fn a_moving_cart_rolls_on_rails_a_mod_answers() {
    let mut level = [0.0; 3];
    crate::game::native_entity_refs::tests::with_game(|game| level = roll(game, true));
    let mut seen = [0.0; 3];
    let mods = vec![ModEntry::new("track", Box::new(Track))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_game(|game| seen = roll(game, false))
    });
    let z = 0.5 + 0.4 * (1.0 - 0.96f64.powi(10)) / 0.04;
    assert!((level[2] - z).abs() < 1e-6, "{level:?} vs z {z}");
    assert_eq!(seen, level);
}
