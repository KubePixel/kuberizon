//! The `held_item_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before an item in a hand is drawn (`ItemStackRenderState.submit` from `ItemInHandLayer`,
    /// `PlayerItemInHandLayer` and `ItemInHandRenderer.renderItem`): asked once a frame for each
    /// hand that holds something, of every mob, player and armour stand in view, of this window's
    /// own player in third and first person, and of its screen previews. Not asked for a map in
    /// first person, which vanilla draws without an item model. `stack` is what is drawn, `context`
    /// how (`FirstPersonRightHand`, `ThirdPersonLeftHand`, `Ground` for a fox's or a panda's,
    /// `Head` for a spyglass at the eye), `holder` the holder's entity id and `off_hand` its hand.
    /// `quads` are the corners of the quads about to be drawn, glint aside, in blocks in the
    /// item's space: the space `draw`'s pose stack starts in, the hand's pose, after its swing and
    /// use animation and before the model's own display transform, which `quads` already hold.
    /// So an outline is each quad again, pushed out along its normal, drawn under `draw`; what
    /// `draw` draws is kept whatever the mod writes below, drawn before the item.
    ///
    /// Write `pose` to move the item: a row-major 3x4 matrix in blocks in that space, the identity
    /// on entry; one with a non-finite value is ignored. Write `light` for the packed light the
    /// item is drawn in, as `draw.light()` and the other draw hooks have it (16 times sky light in
    /// bits 0..8 and 16 times block light in bits 8..16; `0xF0F0` is full bright, not vanilla's
    /// `0xF000F0`), `tint` for the colour it is multiplied by (`0xRRGGBB`, white on entry),
    /// and set `hidden` to leave it out. Every listener sees what the ones before it wrote.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla ItemStackRenderState.submit)"
    )]
    fn held_item_draw(
        stack: &ItemStack,
        context: ItemDisplayContext,
        holder: u32,
        off_hand: bool,
        partial: f32,
        quads: &[ItemQuad],
        draw: &mut dyn BlockEntityDrawContext,
        pose: &mut [f32; 12],
        light: &mut u32,
        tint: &mut u32,
        hidden: &mut bool,
    );
}
