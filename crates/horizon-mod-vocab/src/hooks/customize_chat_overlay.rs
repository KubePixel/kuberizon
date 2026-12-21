//! The `customize_chat_overlay` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The in-game chat is about to be drawn (NeoForge's `CustomizeGuiOverlayEvent.Chat`, in
    /// `Gui.renderChat`): `x` and `y` come in as the chat's bottom-left corner in GUI pixels
    /// (0 and the GUI height minus 40, vanilla's place); move them to draw the chat elsewhere.
    /// `focused` is whether the chat screen is open, and `gui_width`/`gui_height` the scaled GUI
    /// size. Asked once a frame the chat layer draws, focused or not; not while the chat is
    /// hidden (F1 with the chat closed). Only the drawing moves: the chat screen's input box, and
    /// clicks and hovers on messages, stay where vanilla puts them, as with NeoForge.
    /// `scroll` is how many lines the chat is scrolled up (`ChatComponent.chatScrollbarPos`, 0 at
    /// the newest), read only; `y_offset` (0 on entry) moves the chat further down by a fraction
    /// of a GUI pixel, as a mod's `pose.translate(0, f)` does (Chat Animation's slide); a
    /// non-finite value is ignored. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "CustomizeGuiOverlayEvent.Chat",
        cancellable = false
    )]
    fn customize_chat_overlay(
        gui_width: i32,
        gui_height: i32,
        focused: bool,
        x: &mut i32,
        y: &mut i32,
        scroll: i32,
        y_offset: &mut f32,
    );
}
