//! The `sky_attributes` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// What this frame's sky, fog and clouds are drawn with, `partial` ticks past the last tick and
    /// seen from `camera`: the environment attributes at the camera (`EnvironmentAttributeProbe`),
    /// already mixed over the biomes, the time of day, the weather and the packs' layers. A mod may
    /// change each, as a positional layer added last to `EnvironmentAttributeSystem` does:
    /// `sky_color` and `fog_color` (0..=1), `fog_start` and `fog_end` (the environmental fog, in
    /// blocks), `sunrise_color` (its alpha 0 draws no sunrise or sunset), `cloud_color` (its alpha
    /// 0 draws no clouds), `cloud_height` (the layer's bottom, in blocks) and `star_brightness`
    /// (0 draws no stars).
    ///
    /// Lightning's flash, water, lava, blindness and darkness act on what the mods leave, then
    /// `compute_fog_color` and `render_fog` are asked. The light of the world and the server's view
    /// of the sky stay. Colours are kept in 0..=1; a value that isn't finite undoes that value's
    /// change. Asked once a frame in a world, not on the title. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla EnvironmentAttributeSystem.addPositionalLayer)"
    )]
    fn sky_attributes(
        partial: f32,
        camera: [f64; 3],
        sky_color: &mut [f32; 3],
        fog_color: &mut [f32; 3],
        fog_start: &mut f32,
        fog_end: &mut f32,
        sunrise_color: &mut [f32; 4],
        cloud_color: &mut [f32; 4],
        cloud_height: &mut f32,
        star_brightness: &mut f32,
    );
}
