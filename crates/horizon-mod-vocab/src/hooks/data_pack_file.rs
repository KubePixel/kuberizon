//! The `data_pack_file` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// `resource_pack_file` for a world's data packs: file `path` (`data/<namespace>/<path>`) of
    /// pack `pack` (its id in `/datapack`: `file/<name>` for one of the world's folder) as the
    /// world's repository opens it, for everything the server reads of a pack (functions,
    /// recipes, tags, loot, world generation, structures). Set `hide` and the pack does not have
    /// the file: a lower pack's copy, or the game's, counts. Set `replace` and the pack has these
    /// bytes in its place. Asked for every pack of the world, enabled or not, and of Create
    /// World's screen, each time the repository is read, which is more than once as a world opens
    /// and at `/reload`: answer the same for the same options. Possibly off the server thread;
    /// only while a mod listens. Server-side. A later listener sees what an earlier one set. Not
    /// asked for the game's own data, the mods' `data/` or what `data_pack_files` pushed.
    /// `files.read(path)` and `files.list(prefix)` give the pack as shipped.
    #[hook(
        side = "server",
        contract = "listen",
        context = "registration",
        cancellable = false,
        neoforge = "none (vanilla PackResources reads)",
        target = "horizon_client_render::datapack::native_data_pack_file"
    )]
    fn data_pack_file();
}
