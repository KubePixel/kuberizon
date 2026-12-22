#![cfg(test)]
//! `BlockPart::animate_tick` (`Block.animateTick`): each pick of the client's display tick that
//! lands on a block with a part tells it.
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use mod_api::{
    AnimateTickEvent, BlockPart, BlockPos, ClientHost, FluidAnimateTickEvent, Hooks, ModEntry,
    Registrar,
};
use std::sync::{Arc, Mutex};

type Heard = Arc<Mutex<Vec<(BlockPos, BlockPos)>>>;
struct Listener(Heard);
#[mod_api::horizon_part]
impl BlockPart for Listener {
    fn animate_tick(&self, _: &mut dyn ClientHost, event: &mut AnimateTickEvent) {
        self.0.lock().unwrap().push((event.pos, event.player));
    }
}
struct Register(Heard);
#[mod_api::__subscriptions]
impl Hooks for Register {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        let block = r.block_key("minecraft:sand");
        r.block_part(block, Listener(self.0.clone()));
    }
}

#[test]
#[ignore = "daily"]
fn a_block_part_hears_each_display_tick_pick_on_its_block() {
    let heard = Heard::default();
    let mods: mod_api::Mods = vec![ModEntry::new("anim", Box::new(Register(heard.clone())))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let sand = registry.default_state("minecraft:sand").unwrap();
            let stone = registry.default_state("minecraft:stone").unwrap();
            game.world.set(2, 64, 2, sand).unwrap();
            game.world.set(5, 64, 2, stone).unwrap();
            // Two picks of the sand (one twice) and one of the stone.
            game.animate_ticked(vec![[2, 64, 2], [5, 64, 2], [2, 64, 2]], [0, 64, 0]);
            let player = BlockPos::new(0, 64, 0);
            assert_eq!(
                *heard.lock().unwrap(),
                vec![(BlockPos::new(2, 64, 2), player); 2]
            );
        });
    });
}

struct Fluids(Arc<Mutex<Vec<(i32, mod_api::FluidState)>>>);
#[mod_api::__subscriptions]
impl Hooks for Fluids {
    fn fluid_animate_tick(&self, _: &mut dyn ClientHost, event: &mut FluidAnimateTickEvent) {
        self.0.lock().unwrap().push((event.pos.x, event.fluid));
    }
}

/// `Fluid.animateTick` runs for the fluid a pick's block holds: a waterlogged slab's water and a
/// lava block's lava, not a dry block.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_display_tick_of_a_waterlogged_blocks_water() {
    let heard = Arc::<Mutex<Vec<(i32, mod_api::FluidState)>>>::default();
    let mods = vec![ModEntry::new("fluids", Box::new(Fluids(heard.clone())))];
    mod_platform::testing::with_mods(mods.into(), || {
        with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            game.build_registries();
            game.set_allow_commands(true);
            assert!(game.run_command("setblock 1 64 2 minecraft:oak_slab[waterlogged=true]"));
            assert!(game.run_command("setblock 2 64 2 minecraft:oak_slab"));
            assert!(game.run_command("setblock 3 64 2 minecraft:lava"));
            game.animate_ticked(vec![[1, 64, 2], [2, 64, 2], [3, 64, 2]], [0, 64, 0]);
        });
    });
    let heard = heard.lock().unwrap();
    let [(1, water), (3, lava)] = heard[..] else {
        panic!("{heard:?}");
    };
    assert!(water.is_source() && lava.is_source());
    assert_ne!(water.fluid, lava.fluid);
}
