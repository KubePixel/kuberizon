//! The `resource_pack_file` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A file of a client resource pack as the resources load or reload (vanilla's
    /// `PackResources.getResource` and `listResources` as the pack stack opens them): `pack` is the pack's id as the pack screen keeps it
    /// (`file/<name>` for a user pack; a mod's own assets come as their content layer's id) and
    /// `path` the file under it, `assets/<namespace>/<path>`. Set `hide` and this pack does not have the
    /// file: a lower pack's copy, or vanilla's, shows instead. Set `replace` and the pack has these
    /// bytes in its place (a `.mcmeta` beside it still applies). Asked once per file of each
    /// selected pack on every resource load, on the resource loader, after the pack's own overlays
    /// and before `filter` sections of the packs above; only while a mod listens. Client-side.
    /// A later listener sees what an earlier one set. Not asked for vanilla's own
    /// assets or for data packs (`data_pack_files`). `files.read(path)` gives the bytes of any
    /// file of this pack, `files.read(event.path)` this one's, read when asked and not before.
    #[hook(
        side = "client",
        contract = "listen",
        context = "registration",
        cancellable = false,
        version = 2,
        neoforge = "none (vanilla PackResources reads)",
        target = "horizon_client_render::packs::native_resource_pack_file"
    )]
    fn resource_pack_file();
}
