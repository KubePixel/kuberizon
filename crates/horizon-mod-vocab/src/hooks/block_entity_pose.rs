//! The `block_entity_pose` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The pose every block entity at `pos` is drawn under this frame, vanilla's (chests, signs,
    /// skulls, shulker boxes) and the mods' alike, the block's state `state`: a row-major 3x4
    /// matrix in blocks from the block's lower north-west corner, the identity unless a mod sets
    /// it (`BlockEntityRenderDispatcher.submit` with the pose stack moved first, as A Good Place
    /// grows a placed chest in with its block). Asked once a frame for each block entity in
    /// view, before it is drawn; every listener sees the pose the ones before it left. While a
    /// mod listens the block entities' geometry caches are bypassed. Prepared models a mod block
    /// entity draws with `model` keep the block's own pose. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla BlockEntityRenderDispatcher.submit)"
    )]
    fn block_entity_pose();
}
