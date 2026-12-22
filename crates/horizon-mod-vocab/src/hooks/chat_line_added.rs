//! The `chat_line_added` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A chat message was split into a display line (vanilla builds a `GuiMessage.Line` for each,
    /// which Fabric mods patch with Mixin to attach the sender or a timer per line): `message` is the message's id, `line` the line's place in it
    /// (0 at its top) and `text` the line's plain text, as wrapped to the chat's width. The id
    /// counts the messages the chat shows from 1 and stays the message's through every layout, so
    /// a mod keys its per-line data on (`message`, `line`). `again` is false the first time a
    /// message is laid out, right after it is added (for a message from the server, after its
    /// `client_chat_received`), and true when the chat lays its messages out again: a width,
    /// scale or option change, a search, a deletion, or a repeated message joining the one before.
    /// Told for every message the chat shows, the client's own lines included; not for one the
    /// Chat option or a search hides. Set `hide_tag` and the line has no tag
    /// (`GuiMessage.Line.tag` null): no coloured bar at its left, tooltip or icon, for the lines
    /// of this layout. It runs with no host. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        version = 2,
        target = "horizon_client_render::chat::native_chat_line_added",
        neoforge = "none (vanilla GuiMessage.Line; NeoForge adds no event for it)"
    )]
    fn chat_line_added();
}
