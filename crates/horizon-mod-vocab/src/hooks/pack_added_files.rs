//! The `pack_added_files` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The files a pack gets besides its own, as it is opened: names its listing lacks (vanilla's
    /// `PackResources.listResources`), which `resource_pack_file` and `data_pack_file` are never
    /// asked for. `pack` is the pack's id, as there. Push `(path, bytes)` to `added`, `path` from
    /// the pack's root under `assets/`, or `data/` for a data pack (`pack_type`): the pack then has
    /// that file, below the packs above it and above the ones below. A path the pack has already,
    /// or one outside that folder, is left out, and those hooks are not asked for what is added.
    /// `files` lists and reads the pack as shipped. Asked for each selected resource pack on every
    /// resource load, on the resource loader, and for data packs whenever `data_pack_file` is;
    /// only while a mod listens. A later listener sees what an earlier one pushed. Not asked for
    /// the game's own files.
    #[hook(
        side = "both",
        contract = "listen",
        context = "registration",
        cancellable = false,
        neoforge = "none (vanilla PackResources.listResources)",
        target = "horizon_client_render::packs::native_pack_added_files"
    )]
    fn pack_added_files();
}
