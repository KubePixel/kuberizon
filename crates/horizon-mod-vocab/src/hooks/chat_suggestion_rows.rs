//! The `chat_suggestion_rows` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The chat box's list of suggestions was just drawn, showing `entries`, the top one first
    /// (`CommandSuggestions.SuggestionsList.extractRenderState`). What you push to `draws` is drawn
    /// over it: `(0, 0)` is the top left corner of the first entry's text, each row is 12 GUI pixels
    /// high, and the room `chat_suggestion_list`'s `left` made is at negative x. Asked each frame
    /// the list is open. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla CommandSuggestions.SuggestionsList; NeoForge adds no event for it)"
    )]
    fn chat_suggestion_rows(entries: &[String], draws: &mut Vec<GuiDraw>);
}
