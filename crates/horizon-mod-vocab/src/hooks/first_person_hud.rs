//! The `first_person_hud` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Which of the HUD's first-person parts show, for a camera that aims from elsewhere
    /// (`Hud.extractCrosshair`, `Hud.extractCameraOverlays` and `GameRenderer.render3dHud` ask
    /// `CameraType.isFirstPerson`). `crosshair` is the crosshair with its attack indicator, or the
    /// debug one of F3; `scope` the spyglass's scope while the local player scopes. Both arrive
    /// true in first person and false otherwise. The other reasons to hide them stay: F1, a
    /// spectator with nothing to open. Asked wherever a frame draws one of them, so answer
    /// without effects of your own. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla CameraType.isFirstPerson in Hud; NeoForge adds no event for it)"
    )]
    fn first_person_hud(crosshair: &mut bool, scope: &mut bool);
}
