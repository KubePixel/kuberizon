//! The `block_overlay_pose` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The pose the breaking crack (`destroy_stage_0`..`9`, ours and the other players') and the
    /// hit outline of the block at `pos` are drawn under this frame, the block's state `state`:
    /// a row-major 3x4 matrix in blocks from the block's lower north-west corner, the identity
    /// unless a mod sets it, as `block_entity_pose` is for block entities (Mining and Placing
    /// Animations moves them with a block it wobbles: `LevelRenderer.renderBlockDestroyAnimation`
    /// and `renderHitOutline` with the pose stack moved first). Asked once a frame for each crack
    /// and for the outlined block, before they are drawn; every listener sees the pose the ones
    /// before it left. A mod's own crosshair outline and a moving structure's keep theirs.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla LevelRenderer.renderBlockDestroyAnimation, renderHitOutline)"
    )]
    fn block_overlay_pose();
}
