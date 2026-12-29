//! The `night_vision_scale` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// How strong the player's Night Vision shows (`GameRenderer.nightVisionScale`), asked for the
    /// light and for the fog of each frame while the effect is on. `duration` is the ticks it has
    /// left (-1: it never ends), `partial_tick` how far the frame is into the next one. `scale`
    /// holds the game's value: 1, or its blinking in the last 200 ticks; set it to yours, 0 to 1.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla GameRenderer.nightVisionScale)"
    )]
    fn night_vision_scale(duration: i32, partial_tick: f32, scale: &mut f32);
}
