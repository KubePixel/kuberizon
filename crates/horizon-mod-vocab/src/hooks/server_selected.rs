//! The `server_selected` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Multiplayer shows a saved server as selected, by the mouse or a key
    /// (`JoinMultiplayerScreen.onSelectedChange`): asked each time the page's buttons are worked out,
    /// several times a frame while it is open, so compare `index` (its row, from 0) and `address`
    /// with the last ones to notice a change, and answer quickly. Nothing is asked while none or a
    /// LAN game is selected. Edit and Delete open for the selected server. `can_delete` arrives true;
    /// write false to grey out Delete. Treat the address as private player data. No host: it fires
    /// inside the title screen. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_server_selected",
        neoforge = "none (vanilla JoinMultiplayerScreen.onSelectedChange)"
    )]
    fn server_selected(index: u32, name: &str, address: &str, can_delete: &mut bool);
}
