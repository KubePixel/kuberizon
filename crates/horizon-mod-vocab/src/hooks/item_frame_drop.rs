//! The `item_frame_drop` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A broken item frame is about to drop itself (`ItemFrame.getFrameItemStack`), before its item:
    /// change `stack` (the item frame or glow item frame, with the frame's name) to drop it another
    /// way, or empty it to drop none. `entity` is the network id the frame had and `pos` the block it
    /// hung in, in the level `dimension`; it is gone from the level by now. Whatever broke it, the
    /// game's own player included; not asked when it drops nothing (a creative player, the rule off).
    /// Server-side.
    #[hook(
        side = "server",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla ItemFrame.getFrameItemStack; NeoForge adds no event for it)"
    )]
    fn item_frame_drop();
}
