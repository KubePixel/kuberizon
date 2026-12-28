//! The `weather_column` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// One column of rain or snow (`snow`) is about to be drawn, its lower end at the block `pos`
    /// (vanilla's `WeatherEffectRenderer.ColumnInstance`, whose quad is drawn white). `color`
    /// starts as `[1, 1, 1]` and multiplies the texture, so rain can take the biome's water colour;
    /// parts that aren't in 0..=1 are clamped, one that isn't a number keeps white. `texture`
    /// starts as `None`, the pack's `environment/rain` or `environment/snow`: set a sprite id such
    /// as `mymod:environment/pale_rain` (the file
    /// `assets/mymod/textures/environment/pale_rain.png`) to draw that instead; an unknown one
    /// keeps the pack's. The fade with distance, the fall and the light stay the game's.
    ///
    /// Asked for each column in view, each frame (up to 961 with the largest weather radius):
    /// keep it cheap. Not asked where a mod claimed `EnvironmentEffect::Precipitation`. A shader
    /// pack that draws the weather takes the colours, but draws all the rain with one column's
    /// texture. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla WeatherEffectRenderer.extractRenderState)"
    )]
    fn weather_column(
        pos: [i32; 3],
        snow: bool,
        color: &mut [f32; 3],
        texture: &mut Option<String>,
    );
}
