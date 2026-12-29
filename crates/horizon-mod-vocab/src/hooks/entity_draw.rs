//! The `entity_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before a vanilla entity is drawn, whatever draws it (`EntityRenderDispatcher.submit` with
    /// the pose stack moved first, and `EntityRenderer.submit` canceled or replaced): asked once a
    /// frame for each one in view. `kind` is its type: every mob and player (this window's own
    /// included, by its entity id), arrows, spectral arrows and tridents, thrown items
    /// (`minecraft:snowball`, `egg`, `ender_pearl`, `experience_bottle`, the potions, fireballs,
    /// `eye_of_ender`), wind charges, shulker bullets and wither skulls, `firework_rocket`,
    /// `falling_block`, `tnt`, `item`, `experience_orb`, boats and minecarts, `end_crystal`,
    /// `ender_dragon`, `armor_stand`, `painting`, `evoker_fangs`, `fishing_bobber`, `item_frame`
    /// and `glow_item_frame` (what is in it moves and hides with it) and the three displays (a
    /// display's `pose` applies outside its own transformation). An item or
    /// arrow flying to who picked it up is asked too, as vanilla draws it with the same renderer.
    /// Not asked for leash knots and lightning, nor for mod entities.
    /// Client-side.
    ///
    /// Read: `partial` (the partial tick), `position` (where it is drawn this frame, its feet),
    /// `rotation` (yaw and pitch in degrees at `partial`), `velocity` (`getDeltaMovement`, blocks
    /// a tick; zero where the client keeps none: paintings, fangs, bobbers and the dragon),
    /// `on_ground`, `in_ground` (an arrow or trident stuck in a block,
    /// `AbstractArrow.isInGround`), `shake` (an arrow's or trident's `shakeTime - partial`, 0 or
    /// less when it is still), `stack` (the item it is drawn as, or an arrow's or trident's
    /// pickup item), `state` (a falling block's or primed TNT's block) and `light` (packed: sky in
    /// the low byte, block in the next, each level times 16).
    ///
    /// Write `pose` to move what is drawn: a row-major 3x4 matrix in blocks from `position`, axes
    /// along the world's, the identity on entry; its model, layers, held items and a mod's
    /// `render_living_pre`/`post` draws all follow it, so a turn about a falling block's centre is
    /// `T(0, 0.5, 0) * turn * T(0, -0.5, 0)`. Write `offset` (blocks) to draw the entity somewhere
    /// else (`extractRenderState`'s x, y and z): the model moves by it after `pose`, and a mob's
    /// or player's flames, name tag and shadow go with it. Set `hidden` to leave its model and
    /// layers out this frame: `render_living_pre` and `post` are then not asked, and its flames,
    /// name tag and shadow stay (cancel `render_living_pre` to drop those). `draw` starts at
    /// `position` with the world's axes, lit by `light`: what it draws is kept whatever `hidden`
    /// says and is not moved by `pose` or `offset`, so a mod that draws its own hides vanilla's
    /// and draws here. Every listener sees what the ones before it wrote; a `pose` or `offset`
    /// with a non-finite value is ignored. The entity is culled by vanilla's box, before this.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla EntityRenderDispatcher.submit)"
    )]
    fn entity_draw(
        entity: u32,
        kind: &str,
        partial: f32,
        position: [f64; 3],
        rotation: [f32; 2],
        velocity: [f64; 3],
        on_ground: bool,
        in_ground: bool,
        shake: f32,
        stack: Option<&ItemStack>,
        state: Option<BlockState>,
        light: u32,
        draw: &mut dyn BlockEntityDrawContext,
        pose: &mut [f32; 12],
        offset: &mut [f32; 3],
        hidden: &mut bool,
    );
}
