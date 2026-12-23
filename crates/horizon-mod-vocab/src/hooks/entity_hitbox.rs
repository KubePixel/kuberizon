//! The `entity_hitbox` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// An entity's hitbox is about to be drawn, with F3 + B on (`EntityHitboxDebugRenderer.showHitboxes`):
    /// asked once a frame for each entity drawn one, this window's own player in third person
    /// included, `entity` its entity id. Write `color` (`0xAARRGGBB`, opaque white on entry) for its
    /// box: a pearl's in its owner's colour, or a box that fades with the distance. The alpha counts
    /// for the red eye line, the blue view arrow and the green parts of a dragon too, which keep
    /// their colours. Set `box_only` to draw the box without them, `hidden` to draw none of it. Every
    /// listener sees what the ones before it wrote. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        version = 2,
        neoforge = "none (vanilla EntityHitboxDebugRenderer.showHitboxes)"
    )]
    fn entity_hitbox(entity: u32, color: &mut u32, hidden: &mut bool, box_only: &mut bool);
}
