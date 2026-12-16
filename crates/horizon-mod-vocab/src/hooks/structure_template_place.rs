//! The `structure_template_place` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A structure template was just placed in `level` with its origin at `at`
    /// (`StructureTemplate.placeInWorld`: a structure block's load, `/place template`), after its
    /// blocks, block entities and entities. `template` is the template's whole NBT root, the keys
    /// `structure_template_capture` added included (or a `.nbt` file's from another loader, such
    /// as Fabric Underlay's `underlay_overlays`). A position `pos` relative to the template lands at
    /// `transform.apply(pos, [0, 0, 0])` added to `at` (`StructureTemplate.calculateRelativePosition`;
    /// the placement's pivot is the origin). Fired only when the placement placed. Worldgen
    /// structures are not told. Server-side; the host may write.
    #[hook(
        side = "server",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla StructureTemplate.placeInWorld; NeoForge adds no event for it)"
    )]
    fn structure_template_place();
}
