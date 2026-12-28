//! The `render_sky_backdrop` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Draw on the sky, under the sun, the moon and the stars: after the sky's disc, the sunrise
    /// and the resource packs' sky layers, or in the End after its sky box and before its flash.
    /// For a galaxy, an aurora or a glow at the horizon, which `RenderLevelStage::AfterSky` would
    /// draw over the sun. `draw` is the view's `WorldDrawContext` and shares its limits with every
    /// stage; positions are the world's, so a backdrop goes around `view.camera`.
    ///
    /// Asked every frame in a world with a sky, the Overworld's or the End's. Nothing is drawn
    /// while the sky itself is not (under water, blinded). Where a shader pack draws the sky, it
    /// draws at `AfterSky`. Client-only, noncancellable.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla SkyRenderer.renderSunMoonAndStars)",
        cancellable = false
    )]
    fn render_sky_backdrop();
}
