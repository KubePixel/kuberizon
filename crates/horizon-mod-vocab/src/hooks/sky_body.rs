//! The `sky_body` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The sun or the moon is about to be placed in this frame's sky
    /// (`SkyRenderer.renderSun` and `renderMoon`). `turn` is its rotation by columns: the body is
    /// a square lying 100 blocks up, its half side `size` (30 for the sun, 20 for the moon), and
    /// `turn` takes that to where it stands around the camera, starting as the game's own from the
    /// time of day. Clear `shown` to leave the body out, for one a mod draws itself. A value that
    /// isn't finite undoes that value's change.
    ///
    /// [`SkyBody::Sunrise`] is asked while the sky has one, and takes only `shown`: hidden, the fog
    /// still takes the sunrise's colour, as it does not with `sky_attributes`. The light and the
    /// shadows of a shader pack stay where the time of day puts them. Asked each frame for each
    /// body of the Overworld's sky. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla SkyRenderer.renderSun, renderMoon and renderSunriseAndSunset)"
    )]
    fn sky_body(body: SkyBody, turn: &mut [[f32; 3]; 3], size: &mut f32, shown: &mut bool);
}
