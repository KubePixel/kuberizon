//! The `cloud_time` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The clouds are about to be drawn (`CloudRenderer.render`): `time` arrives as the game time in
    /// ticks, the partial tick included, that says how far they drifted (one cell each 400 ticks).
    /// Change it to move them faster, slower or not at all. A shader pack's `cloudTime` follows. A
    /// non-finite value is ignored. Asked every frame the clouds are drawn. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla CloudRenderer.render; NeoForge adds no event for it)"
    )]
    fn cloud_time();
}
