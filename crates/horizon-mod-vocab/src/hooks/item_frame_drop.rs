//! The `item_frame_drop` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A broken item frame is about to drop itself (`ItemFrame.getFrameItemStack`), before its item:
    /// change `stack` (the item frame or glow item frame, with the frame's name) to drop it another
    /// way, or empty it to drop none. `entity` is the frame's network id and `pos` the block it
    /// hangs in, in the level `dimension`; it is still in the level here, so its attachments answer,
    /// and it leaves right after. Whatever breaks it, a single player's hit included; not asked when
    /// it drops nothing (a creative player, the rule off). Server-side.
    #[hook(
        side = "server",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla ItemFrame.getFrameItemStack; NeoForge adds no event for it)"
    )]
    fn item_frame_drop();
}
