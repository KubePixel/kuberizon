//! The `render_item_in_frame` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before a visible item frame's item or map is drawn. Cancel hides the item, not the frame.
    #[notes = r#"## Item frame rendering

`render_item_in_frame(entity_id, pos, stack, canceled)` runs before a visible item frame draws its item or map, including glow and invisible frames. Set `canceled` to hide the item without hiding the frame. `invisible` says whether the frame itself is (`ItemFrameRenderState.isInvisible`). `offset` moves the item in blocks along the frame's own axes, +Z toward the wall it hangs on, and `scale` (1.0 on entry) scales it about its middle: the `translate` and `scale` a mod adds to the pose. A non-finite value is ignored."#]
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "RenderItemInFrameEvent",
        cancellable = true,
        version = 2
    )]
    fn render_item_in_frame(
        entity_id: u32,
        pos: [i32; 3],
        stack: &ItemStack,
        canceled: &mut bool,
        invisible: bool,
        offset: &mut [f32; 3],
        scale: &mut f32,
    );
}
