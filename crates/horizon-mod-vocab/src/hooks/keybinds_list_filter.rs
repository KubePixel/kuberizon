//! The `keybinds_list_filter` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The game's Key Binds screen (`KeyBindsScreen`, Options > Controls > Key Binds) is about to
    /// list its rows: `binds` are every mapping it can show, as `ClientHost::all_keybinds` gives
    /// them, `search` the text in its search box, and `shown[i]` whether `binds[i]` is listed,
    /// filled with the screen's own search (the label holds the text) before the first mod is
    /// asked. Set entries to filter the list as Controlling's search, conflict and unbound filters
    /// do; the screen keeps its rows, key capture and conflict colours, and its own order and
    /// categories. Asked when the page opens and after each click or key on it, so answer from
    /// `search` and `binds` alone. A missing entry is shown. Add buttons through
    /// `screen_init_post` (the page is `key_binds`). Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla KeyBindsScreen / KeyBindsList; Controlling replaces the screen with a Mixin)"
    )]
    fn keybinds_list_filter();
}
