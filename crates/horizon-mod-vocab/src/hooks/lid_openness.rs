//! The `lid_openness` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// How far open a vanilla chest, ender chest or shulker box is drawn this frame
    /// (`ChestLidController.getOpenness`, `ShulkerBoxBlockEntity.getProgress`): asked for each one in
    /// view before its model is posed, up to a few times a frame for a double chest, whose lid takes
    /// the greater of its halves' answers. `openness` starts at vanilla's, 0 shut to 1 open; a chest's
    /// lid turns by it through vanilla's own curve, and a shulker box's lid rises half a block by it.
    /// `turn` is how much of its 270 degrees a shulker box's lid has turned, vanilla's `openness`; a
    /// chest does not read it. Values past 1 overshoot. One that is not finite leaves vanilla's.
    /// Drawing only: sounds, collision and what can open stay the same. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla ChestLidController.getOpenness)"
    )]
    fn lid_openness(pos: [i32; 3], openness: &mut f32, turn: &mut f32);
}
