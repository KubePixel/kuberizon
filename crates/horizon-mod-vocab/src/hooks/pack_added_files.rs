//! The `pack_added_files` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The files a client resource pack gets besides its own, as the resources load or reload:
    /// names its listing lacks (vanilla's `PackResources.listResources`), which
    /// `resource_pack_file` is never asked for. `pack` is the pack's id, as there. Push
    /// `(path, bytes)` to `added`, `path` from the pack's root under `assets/`: the pack then has
    /// that file, below the packs above it and above the ones below. A path the pack has already,
    /// or one outside `assets/`, is left out, and `resource_pack_file` is not asked for what is
    /// added. `files` lists and reads the pack as shipped. Asked once per selected pack on every
    /// resource load, on the resource loader; only while a mod listens. A later listener sees what
    /// an earlier one pushed. Not asked for vanilla's own assets.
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
