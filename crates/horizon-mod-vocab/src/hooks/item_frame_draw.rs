//! The `item_frame_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The model of the item frame `entity_id`, at the block `pos`, is about to be drawn
    /// (`ItemFrameRenderer.submit`): `glow` for a glow item frame and `map` while it holds a map, whose
    /// model is a wider one. `tint` arrives as 0xFFFFFF and multiplies the model's colours
    /// (`0xRRGGBB`); set `canceled` and the frame is not drawn, its item still is
    /// (`render_item_in_frame`). Not asked for an invisible frame, which has no model. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        cancellable = true,
        neoforge = "none (vanilla ItemFrameRenderer.submit; NeoForge adds no event for it)"
    )]
    fn item_frame_draw();
}
