//! The `chat_input_offset` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The chat screen is about to draw its input box and the band behind it (`ChatScreen.render`):
    /// set `y_offset` to draw both that many GUI pixels further down, fractions included, as a
    /// `pose.translate(0, y)` around them does (a box that slides in). Only the drawing moves: clicks,
    /// the text cursor and the command suggestions stay. A non-finite value is ignored. Asked once a
    /// frame while the chat screen is open. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla ChatScreen.render; NeoForge adds no event for it)"
    )]
    fn chat_input_offset();
}
