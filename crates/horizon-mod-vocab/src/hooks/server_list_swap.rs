//! The `server_list_swap` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The player moves a saved server one row in the Multiplayer list
    /// (`ServerSelectionList.OnlineServerEntry.swap`): with the arrows on its icon, Shift and an
    /// arrow key, a controller, or by dragging it, which asks once for each row it passes. `from`
    /// and `to` are the two rows, neighbours, with the name and address of the server on each.
    /// Cancel and both stay where they are; nothing is saved. Treat the addresses as private player
    /// data. No host: it fires inside the title screen. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        target = "horizon_client_lib::list_hooks::native_server_list_swap",
        neoforge = "none (vanilla ServerSelectionList.OnlineServerEntry.swap)"
    )]
    fn server_list_swap(
        from: u32,
        from_name: &str,
        from_address: &str,
        to: u32,
        to_name: &str,
        to_address: &str,
        canceled: &mut bool,
    );
}
