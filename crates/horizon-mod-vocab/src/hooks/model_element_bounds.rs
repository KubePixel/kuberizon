//! The `model_element_bounds` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The block and item models are about to be read, at startup and at every resource reload:
    /// how far the `from` and `to` of a model's elements may reach, in sixteenths of a block
    /// (`CuboidModelElement.Deserializer.getPosition`). `min` and `max` are vanilla's -16 and 32
    /// on entry; a model with an element past them is refused and shows as missing. Lower `min`
    /// or raise `max` (`f32::NEG_INFINITY` and `f32::INFINITY` for no limit) to let the packs'
    /// bigger models in. They only widen: a `min` above -16 or a `max` below 32 counts as
    /// vanilla's. A far part of a block's model still belongs to its block's chunk section: it is
    /// not drawn while that is out of view. Asked on the resource loader, before any model; every
    /// listener sees what the ones before it wrote. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        context = "registration",
        cancellable = false,
        neoforge = "none (vanilla CuboidModelElement.Deserializer.getPosition)",
        target = "horizon_client_render::model_library::native_model_element_bounds"
    )]
    fn model_element_bounds();
}
