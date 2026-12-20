//! `block_overlay_pose`: the crack and hit outline of a block a mod wobbles move with it (Mining
//! and Placing Animations' `renderBlockDestroyAnimation` / `renderHitOutline` mixin).
#![cfg(test)]
use crate::game::native_entity_refs::tests::with_client_game;
use mod_api::{ClientHost, Hooks, ModEntry};

struct Lift;
#[mod_api::__subscriptions]
impl Hooks for Lift {
    fn block_overlay_pose(
        &self,
        _: &dyn ClientHost,
        event: &mut mod_api::BlockOverlayPoseEvent<'_>,
    ) {
        if event.pos == [5, 64, 5] {
            // Half size about the block's corner, raised a block: x' = x / 2, y' = y / 2 + 1.
            *event.pose = [0.5, 0., 0., 0., 0., 0.5, 0., 1., 0., 0., 0.5, 0.];
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_poses_the_crack_and_the_outline_of_a_block() {
    let mods = vec![ModEntry::new("lift", Box::new(Lift))].into();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let pose = game.block_overlay_pose([5, 64, 5], 1).expect("posed");
            // Another block keeps the identity: no pose.
            assert_eq!(game.block_overlay_pose([6, 64, 5], 1), None);
            // The outline's top edge (y = 65) lands at 64 + 1/2 + 1 = 65.5, x from 5 to 5.5.
            let edges =
                crate::game::pose_edges(pose, [5, 64, 5], vec![[5.0, 65.0, 5.0, 6.0, 65.0, 5.0]]);
            assert_eq!(edges, [[5.0, 65.5, 5.0, 5.5, 65.5, 5.0]]);
            // A crack vertex at the block's top corner (camera-relative) moves the same way.
            let camera = glam::DVec3::new(0.0, 60.0, 0.0);
            let mut v: horizon_client::mesher::Vertex = bytemuck::Zeroable::zeroed();
            v.pos = [6.0, 5.0, 6.0];
            v.normal = [0, 127, 0, 0];
            let mut out = [v];
            crate::game::Game::pose_vertices(pose, [5, 64, 5], camera, &mut out);
            assert_eq!(out[0].pos, [5.5, 5.5, 5.5]);
            assert_eq!(out[0].normal[1], 127);
        });
    });
    // With no listener there is nothing to ask.
    mod_platform::testing::with_mods(Vec::new().into(), || {
        with_client_game(|game| assert_eq!(game.block_overlay_pose([5, 64, 5], 1), None));
    });
}
