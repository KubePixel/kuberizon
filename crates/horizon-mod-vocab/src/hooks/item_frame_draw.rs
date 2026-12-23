//! The `item_frame_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The model of the item frame `entity_id`, at the block `pos`, is about to be drawn
    /// (`ItemFrameRenderer.submit`): `glow` for a glow item frame and `map` while it holds a map, whose
    /// model is a wider one. `tint` arrives as 0xFFFFFF and multiplies the model's colours
    /// (`0xRRGGBB`); set `canceled` and the frame is not drawn, its item still is
    /// (`render_item_in_frame`). Not asked for an invisible frame, which has no model. `tint_wood`
    /// arrives true; set it to false and `tint` leaves the border, the model's `#wood` texture, as
    /// it is, colouring the leather alone. Client-side.
    #[hook(
        side = "client",
        version = 2,
        contract = "cancel",
        out = "canceled",
        cancellable = true,
        neoforge = "none (vanilla ItemFrameRenderer.submit; NeoForge adds no event for it)"
    )]
    fn item_frame_draw(
        entity_id: u32,
        pos: [i32; 3],
        glow: bool,
        map: bool,
        tint: &mut u32,
        canceled: &mut bool,
        tint_wood: &mut bool,
    );
}
