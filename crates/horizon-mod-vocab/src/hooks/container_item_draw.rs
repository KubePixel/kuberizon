//! The `container_item_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A container screen is about to draw an item: a slot's stack (`carried` false,
    /// `AbstractContainerScreen.renderSlot`) or the stack at the cursor (`carried` true,
    /// `renderFloatingItem`, a quick craft drag's leftover included). `at` is the item's
    /// top-left corner in GUI pixels: for a slot, the top-left of its box in
    /// `MenuRef::slot_boxes`. Write `scale` (1 leaves it) to scale the item, its count and its
    /// damage bar about the item's centre, and `offset` (GUI pixels) to move them, as a pickup
    /// animation does with a pose push around the call; write `rotation` (radians, clockwise on
    /// the screen as `Matrix3x2f.rotate`) to turn them about the item's centre. Every listener sees the values the one
    /// before wrote. Asked once per drawn item each frame, on the client; an empty slot is not
    /// asked. Client-side.
    #[hook(
        side = "client",
        version = 2,
        contract = "listen",
        neoforge = "none (vanilla AbstractContainerScreen.renderSlot / renderFloatingItem)"
    )]
    fn container_item_draw(
        carried: bool,
        at: [f32; 2],
        offset: &mut [f32; 2],
        scale: &mut f32,
        rotation: &mut f32,
    );
}
