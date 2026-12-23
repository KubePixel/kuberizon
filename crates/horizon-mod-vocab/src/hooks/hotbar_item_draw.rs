//! The `hotbar_item_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A hotbar slot is about to draw its item (`Hud.extractSlot`, from `extractItemHotbar`):
    /// asked each frame the item hotbar shows, for slots 0 to 8 in order, empty ones included, and
    /// then for the off hand (`slot` 40) while it holds something. `stack` is what the slot holds,
    /// None for an empty one, `selected` whether it is the selected slot, `at` its item's top-left
    /// corner in GUI pixels (16 by 16) and `partial` the partial tick. `draw` paints under the
    /// item and over the hotbar's panel and selection: a background, a glow, or an emptied slot's
    /// last stack.
    ///
    /// Write `pop` for the pickup squeeze (`ItemStack.getPopTime - partial`, 5 down to 0): 0 draws
    /// none. Write `scale` (1 leaves it) to scale the item, its count and its damage bar about the
    /// item's centre, and `offset` (GUI pixels) to move them; set `hidden` to leave them out.
    /// `decorations_scale` (1 leaves it) scales the count and the damage bar alone, on top of
    /// `scale`: `1.0 / scale` keeps them at their own size while the item grows.
    /// Every listener sees the values the one before wrote; non-finite ones are ignored. Not asked
    /// for a spectator's hotbar or while a mod cancels the `minecraft:hotbar` layer. Client-side.
    #[hook(
        side = "client",
        version = 2,
        contract = "listen",
        neoforge = "none (vanilla Hud.extractSlot)"
    )]
    fn hotbar_item_draw(
        draw: &mut dyn DrawContext,
        slot: u32,
        stack: Option<&ItemStack>,
        selected: bool,
        at: [f32; 2],
        partial: f32,
        pop: &mut f32,
        scale: &mut f32,
        offset: &mut [f32; 2],
        hidden: &mut bool,
        decorations_scale: &mut f32,
    );
}
