//! The `overlay_message` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client is about to show `message` above the hotbar (`Gui.setOverlayMessage`), whoever sent
    /// it: the server's action bar, the game itself ("mount.onboard", a sleep count, a full chest) or
    /// a mod. Change `message` to show another text, or set `cancel` and what showed stays as it was.
    /// `animate` is a record's rainbow text. A text the
    /// API's form cannot hold is not told. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        cancellable = true,
        neoforge = "none (vanilla Gui.setOverlayMessage; NeoForge adds no event for it)"
    )]
    fn overlay_message(message: &mut Text, animate: bool, cancel: &mut bool);
}
