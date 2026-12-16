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
