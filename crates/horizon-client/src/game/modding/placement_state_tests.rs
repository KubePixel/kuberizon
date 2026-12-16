#![cfg(test)]
//! `LevelRef::block_state_for_placement` (`level_block_state_for_placement`): what
//! `getStateForPlacement` and `BlockItem.getPlacementState` give a mod's `BlockPlaceContext`
//! without placing anything (Underlay's overlays).
use super::native_entity_refs::tests::with_game;
use horizon_client::chunk::Chunk;
use horizon_core::geometry::Direction;
use horizon_core::position::BlockPos;
use mod_api::{PlacementContext, ServerHost};
use std::sync::Arc;

/// A click on `face` of the stone at 5 64 5 at `hit`, for the block at `pos`, holding `item`.
fn click(pos: [i32; 3], face: Direction, hit: [f64; 3], item: &str) -> PlacementContext {
    let mut ctx = PlacementContext::new(
        BlockPos::new(pos[0], pos[1], pos[2]),
        face,
        mod_api::__private::item_key(item),
    );
    ctx.hit_pos = BlockPos::new(5, 64, 5);
    ctx.hit = hit;
    ctx
}

#[test]
#[ignore = "daily"]
fn a_mod_reads_the_state_a_placement_would_get() {
    with_game(|game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        game.native_lifecycle
            .begin_open(mod_api::Authority::IntegratedServer);
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(5, 64, 5, stone).unwrap();
        let level = game.level("minecraft:overworld").unwrap();
        let trapdoor = game.block_key("minecraft:oak_trapdoor");
        let slab = game.block_key("minecraft:oak_slab");
        assert!(trapdoor.is_some() && slab.is_some());
        let host: &mut dyn ServerHost = game;
        let mut read = |block, ctx: PlacementContext| {
            let state = level.block_state_for_placement(host, block, &ctx)?;
            host.block_state_string(state)
        };
        // TrapDoorBlock: a side click on the upper half hangs it from the top, facing the face.
        let east_high = click(
            [6, 64, 5],
            Direction::East,
            [6.0, 64.75, 5.5],
            "minecraft:oak_trapdoor",
        );
        let state = read(trapdoor, east_high).unwrap();
        assert!(
            state.contains("facing=east") && state.contains("half=top"),
            "{state}"
        );
        let east_low = click(
            [6, 64, 5],
            Direction::East,
            [6.0, 64.25, 5.5],
            "minecraft:oak_trapdoor",
        );
        let state = read(trapdoor, east_low).unwrap();
        assert!(state.contains("half=bottom"), "{state}");
        // SlabBlock: on top of a block, the bottom half.
        let top = click(
            [5, 65, 5],
            Direction::Up,
            [5.5, 65.0, 5.5],
            "minecraft:oak_slab",
        );
        let state = read(slab, top).unwrap();
        assert!(state.contains("type=bottom"), "{state}");
        // StandingAndWallBlockItem: a torch on the side of the stone is a wall torch facing out;
        // on its top, the standing torch.
        let side = click(
            [6, 64, 5],
            Direction::East,
            [6.0, 64.5, 5.5],
            "minecraft:torch",
        );
        assert_eq!(
            read(None, side).as_deref(),
            Some("minecraft:wall_torch[facing=east]")
        );
        let up = click(
            [5, 65, 5],
            Direction::Up,
            [5.5, 65.0, 5.5],
            "minecraft:torch",
        );
        assert_eq!(read(None, up).as_deref(), Some("minecraft:torch"));
        // An item that places no block gives nothing.
        let stick = click(
            [5, 65, 5],
            Direction::Up,
            [5.5, 65.0, 5.5],
            "minecraft:stick",
        );
        assert_eq!(read(None, stick), None);
    });
}
