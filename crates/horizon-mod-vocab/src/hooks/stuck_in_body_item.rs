//! The `stuck_in_body_item` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before one arrow or bee stinger stuck in a player's body is drawn
    /// (`StuckInBodyLayer.submitStuckItem`, of `ArrowLayer` and `BeeStingerLayer`): asked once a
    /// frame for each one drawn, on each player in view and this window's own in third person.
    /// `entity` is the player's entity id, `kind` is `minecraft:arrow` or `minecraft:bee_stinger`,
    /// and `index` counts that kind's from 0; the same `index` keeps its place on the body from
    /// frame to frame. `direction` is the vector vanilla turns it along (`-(2 * mid - 1)` per axis,
    /// `mid` its random point in the body part's box): vanilla's turns are
    /// `y = atan2(direction[0], direction[2])` then, about z,
    /// `atan2(direction[1], hypot(direction[0], direction[2]))`, in degrees and with 90 taken off
    /// the first. `draw`'s pose stack starts at that point on the posed body part, turned with it,
    /// before those turns, in blocks and lit by `light` (packed: sky in the low byte, block in the
    /// next, each level times 16); what it draws is kept. Set `hidden` to leave vanilla's arrow or
    /// stinger out, so a mod that draws its own hides it and draws under `draw`. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla StuckInBodyLayer.submitStuckItem)"
    )]
    fn stuck_in_body_item(
        entity: u32,
        kind: &str,
        index: u32,
        direction: [f32; 3],
        partial: f32,
        light: u32,
        draw: &mut dyn BlockEntityDrawContext,
        hidden: &mut bool,
    );
}
