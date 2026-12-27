//! The `vanilla_block_entity_submit` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A vanilla block entity was drawn at `pos` this frame, block `block` (`minecraft:skeleton_skull`,
    /// `minecraft:decorated_pot`) in state `state`, by its vanilla renderer
    /// (`BlockEntityRenderer.submit`: `SkullBlockRenderer`, `DecoratedPotRenderer`, chests, banners,
    /// signs, bells and the others Horizon draws, a vault's turning item and a campfire's food):
    /// asked once a frame for each one in view that drew something, after its own geometry. Add geometry with the draw helpers under `draw`'s pose
    /// stack, which starts at the block's lower north-west corner, in blocks, with the block's
    /// light, as `block_entity_submit` draws; `draw.keep()` does nothing here. Set `canceled` to
    /// leave the vanilla geometry out this frame, keeping what the mods drew. While a mod listens
    /// the block entities' geometry caches are bypassed, so each is drawn afresh every frame.
    /// Neither NeoForge nor Fabric has an event here; Fabric mods (Skin Layers 3D, Glow Up) mixin
    /// into the vanilla renderers' `submit`. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "none (vanilla BlockEntityRenderer.submit)",
        cancellable = true
    )]
    fn vanilla_block_entity_submit();
}
