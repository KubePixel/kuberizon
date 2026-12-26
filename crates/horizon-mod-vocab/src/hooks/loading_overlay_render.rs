//! The `loading_overlay_render` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A frame of the branded loading overlay (`LoadingOverlay.extractRenderState`) is about to be
    /// drawn, for a mod that animates it. `size` is the GUI's width and height in GUI pixels.
    /// Push to `quads` parts of the mod's own textures: they are drawn over the logo and the bar
    /// (one with `behind` set under them, over the background), in order, before any resource
    /// reload has ended and with no level or host yet. Write
    /// `progress` (0 to 1) to move the bar elsewhere, as pinning `currentProgress` does.
    ///
    /// Set `hold` in each frame that must not be the last: at `Startup` the overlay stays over the
    /// title screen and takes its input, at `Reload` the loaded resources wait to be applied, at
    /// `Preview` its time runs on. With `hold` false the overlay ends when the game's own work
    /// does; at `Startup` that is at once unless a world is waiting to open, and the hook is not
    /// asked again. A window that draws no frame for a second is not held. Nothing else ends a
    /// hold, so give an animation its length.
    ///
    /// `alpha` is the opacity of the whole overlay, 1 on entry. At `Startup` a lower one shows the
    /// title screen through it: hold and lower it for `LoadingOverlay`'s fade out (one second).
    /// In the other phases nothing is drawn under the overlay.
    ///
    /// Push to `sounds` to play the mod's own samples from this frame on: there is no host to ask
    /// `play_local_pcm` of, and at `Startup` no sound engine either (the first one opens the
    /// output). They go on when the game takes over.
    ///
    /// Every listener sees what the ones before it wrote; keep a `hold` another set. The colours,
    /// the logo and the bar are `loading_overlay_style`'s, asked after this one. Not asked for the
    /// unbranded boot frame, for a client that starts without a loading screen or for the screens
    /// of a world's loading. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla LoadingOverlay.extractRenderState)"
    )]
    fn loading_overlay_render(
        phase: LoadingOverlayPhase,
        size: [f32; 2],
        progress: &mut f32,
        alpha: &mut f32,
        quads: &mut Vec<LoadingOverlayQuad>,
        sounds: &mut Vec<LoadingOverlaySound>,
        hold: &mut bool,
    );
}
