//! The `structure_template_capture` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A structure template is being filled from the box of `size` blocks whose minimum corner is
    /// `origin` in `level` (`StructureTemplate.fillFromWorld`: a structure block's save, and the
    /// template it keeps in memory). Put what the mod keeps of that box into `data`, keyed as it
    /// likes (Underlay writes `underlay_overlays`, positions relative to `origin`): every key is
    /// written into the template's NBT root beside vanilla's, saved to the `.nbt` file with it and
    /// handed back to `structure_template_place` when the template is placed. Vanilla's own keys
    /// (`size`, `palette`, `palettes`, `blocks`, `entities`, `DataVersion`) are never replaced.
    /// Worldgen structures are not captured from a world and are not told. Server-side; the host
    /// is read-only.
    #[hook(
        side = "server",
        contract = "listen",
        host = "read",
        cancellable = false,
        neoforge = "none (vanilla StructureTemplate.fillFromWorld; NeoForge adds no event for it)"
    )]
    fn structure_template_capture();
}
