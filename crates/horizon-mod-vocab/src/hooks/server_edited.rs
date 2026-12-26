//! The `server_edited` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Done was pressed in Edit Server Info (`ManageServerScreen.onAdd`) and the server is saved:
    /// what it was called and its address before, and now. Either pair may be equal. A server that is
    /// added fires nothing. The list opens again right after and asks `server_list_order` with the new
    /// ones. Treat the addresses as private player data. No host: it fires inside the title screen.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        target = "horizon_client_lib::list_hooks::native_server_edited",
        neoforge = "none (vanilla ManageServerScreen.onAdd)"
    )]
    fn server_edited(old_name: &str, old_address: &str, name: &str, address: &str);
}
