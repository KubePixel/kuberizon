//! The `tab_list_name` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The player list is about to show a player's name (`PlayerTabOverlay.getNameForDisplay`), once
    /// a frame for each listed player while it is held open: `player` is the player's UUID and `name`
    /// the profile name. `display` arrives as the name drawn: the display name the server set, or the
    /// name with its team's colour, prefix and suffix, in italics for a spectator. Change it, for
    /// example to put a badge in front; the list makes room for it. Only what this client draws
    /// changes: the order, the narrator and `client_tab_list` keep the game's name. A text the API's
    /// form cannot hold is not told. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla PlayerTabOverlay.getNameForDisplay)"
    )]
    fn tab_list_name(player: u128, name: &str, display: &mut Text);
}
