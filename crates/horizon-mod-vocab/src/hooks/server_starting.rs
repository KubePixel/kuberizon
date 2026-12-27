//! The `server_starting` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0005

pub trait Hooks {
    /// Fired once after `server_about_to_start`, when the data packs are read (reload listeners
    /// and `tags_updated` ran) and no level is open yet, before the server accepts play, on both
    /// integrated and dedicated servers. A startup that fails to read them never fires this and
    /// still reaches `server_stopped`.
    #[hook(
        side = "server",
        contract = "listen",
        neoforge = "ServerStartingEvent",
        cancellable = false,
        fabric = "ServerLifecycleEvents.SERVER_STARTING",
    )]
    fn server_starting();
}
