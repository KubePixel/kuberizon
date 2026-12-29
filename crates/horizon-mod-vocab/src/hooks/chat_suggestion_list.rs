//! The `chat_suggestion_list` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The chat box's list of suggestions is about to open with `entries`, in its order
    /// (`CommandSuggestions.SuggestionsList`). `x` is the left edge of their text in GUI pixels:
    /// change it to move the list. `left` starts at 0: that many pixels more of the list's
    /// background go before the text, for `chat_suggestion_rows` to draw in. A list that would
    /// begin left of the window begins at its edge. It runs with no host. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_render::chat::native_chat_suggestion_list",
        neoforge = "none (vanilla CommandSuggestions.SuggestionsList; NeoForge adds no event for it)"
    )]
    fn chat_suggestion_list(entries: &[String], x: &mut i32, left: &mut i32);
}
