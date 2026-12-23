//! The `chat_line_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A line of the chat is about to be drawn, once a frame for each line in view, the newest last
    /// (`ChatComponent.forEachLine`): line `line` of the message `message`, both as
    /// `chat_line_added` numbers them, `age` ticks after the message came (with the partial tick) and
    /// `focused` while the chat screen is open. `alpha` arrives as vanilla's opacity of the line, its
    /// background and its tag (1 for 180 ticks and while focused, then gone over 20); set it from 0 to
    /// 1 to fade the line, 0 leaves it out. `background_alpha` arrives empty and the background follows
    /// `alpha`; set it to give the background an opacity of its own (1 is vanilla's, which the text
    /// background option then scales), also under a text `alpha` hides. A number out of that range is
    /// clamped, NaN is ignored. It runs with no host. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        version = 2,
        target = "horizon_client_render::chat::native_chat_line_draw",
        neoforge = "none (vanilla ChatComponent.forEachLine; NeoForge adds no event for it)"
    )]
    fn chat_line_draw();
}
