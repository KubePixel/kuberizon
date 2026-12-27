//! The `skull_draw` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A skull or head was drawn (`SkullBlockRenderer.submitSkull`): asked once a frame for each
    /// one placed in the world and each one a mob, player or armour stand wears
    /// (`CustomHeadLayer`), right after its own model. `kind` is its `SkullBlock.Type` (`player`,
    /// `skeleton`, `wither_skeleton`, `zombie`, `creeper`, `piglin`, `dragon`) and `skin` the atlas
    /// sprite it drew with, a player head's profile skin (its pixels: `ClientHost::skin_pixels`).
    /// `pos` is the block's place, None for a worn one, and `wearer` the id of the entity that
    /// wears it, None for a placed one. `draw` starts at the model's root as vanilla poses it, in
    /// blocks with y down: the head's cube spans -0.25 to 0.25 in x and z and -0.5 to 0 in y,
    /// and its face looks to -z. What it draws is kept whatever the mod sets.
    ///
    /// Set `hat_hidden` to leave out a `player` or `zombie` head's second layer (the `hat` part),
    /// to draw it in 3D instead (for worn heads and items, `ClientHost::set_skin_meshes` does it
    /// once), and `hidden` to leave out the whole head. Not asked for a head
    /// drawn as an item: in a hand `held_item_draw` hides it and draws in its place
    /// (`ClientHost::head_item_skin` gives its skin). Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla SkullBlockRenderer.submitSkull)"
    )]
    fn skull_draw(
        kind: &str,
        skin: &str,
        pos: Option<[i32; 3]>,
        wearer: Option<u32>,
        partial: f32,
        light: u32,
        draw: &mut dyn BlockEntityDrawContext,
        hat_hidden: &mut bool,
        hidden: &mut bool,
    );
}
