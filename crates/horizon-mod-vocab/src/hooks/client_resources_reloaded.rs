//! The `client_resources_reloaded` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0099

pub trait Hooks {
    /// Render-thread notification after a resource-pack reload has applied successfully.
    /// Atlas, models, renderer and client caches already refer to the new resources.
    /// Selection/F3+T and server-pack reloads share this point; initial startup does not
    /// (`client_setup` is the once-only moment after the initial load). The last step of the
    /// reload, in the phase it was asked in: a mod may read its config files, stop its sounds,
    /// free its textures and look at the world, as in a client tick.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "ClientResourceLoadFinishedEvent"
    )]
    fn client_resources_reloaded();
}
