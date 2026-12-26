use super::*;
use horizon_client::audio::Audio;
use horizon_client::hud::HudAtlas;
use horizon_client::settings::Settings;
use mod_api::{LoadingOverlayPhase, LoadingOverlayQuad, LoadingOverlaySound};

/// What mods made of one frame of the loading overlay.
pub(in crate::game) struct LoadingOverlayFrame {
    pub(in crate::game) phase: LoadingOverlayPhase,
    pub(in crate::game) progress: f32,
    pub(in crate::game) alpha: f32,
    quads: Vec<LoadingOverlayQuad>,
    pub(in crate::game) sounds: Vec<LoadingOverlaySound>,
    pub(in crate::game) hold: bool,
}

impl LoadingOverlayFrame {
    /// The frame of an overlay `batch` is about to draw.
    pub(in crate::game) fn ask(phase: LoadingOverlayPhase, batch: &HudBatch, done: f32) -> Self {
        let (mut progress, mut alpha) = (done, 1.0);
        let mut frame = Self {
            phase,
            progress,
            alpha,
            quads: Vec::new(),
            sounds: Vec::new(),
            hold: false,
        };
        Game::native_loading_overlay_render(mod_api::__private::LoadingOverlayRenderCall {
            phase,
            size: [batch.width, batch.height],
            progress: &mut progress,
            alpha: &mut alpha,
            quads: &mut frame.quads,
            sounds: &mut frame.sounds,
            hold: &mut frame.hold,
        });
        let unit = |v: f32, or: f32| if v.is_nan() { or } else { v.clamp(0.0, 1.0) };
        frame.progress = unit(progress, done);
        frame.alpha = unit(alpha, 1.0);
        frame
    }

    /// Draws its quads over the overlay, or those for `behind` the logo and the bar.
    pub(in crate::game) fn draw_quads(&self, batch: &mut HudBatch, atlas: &HudAtlas, behind: bool) {
        for quad in self.quads.iter().filter(|quad| quad.behind == behind) {
            if quad.src.iter().chain(&quad.dst).all(|v| v.is_finite()) {
                let [a, r, g, b] = quad.argb.to_be_bytes();
                batch.picture_part(
                    atlas,
                    &texture_name(&quad.texture),
                    Some(quad.src),
                    quad.dst,
                    rgba(r, g, b, a),
                );
            }
        }
    }

    /// Plays its sounds before there is a game, opening the output for the first of them.
    pub(in crate::game) fn play_at_startup(
        &mut self,
        audio: &mut Option<Audio>,
        settings: &Settings,
        vanilla: &std::path::Path,
    ) {
        for sound in self.sounds.drain(..) {
            if !local_pcm_ok(
                &sound.play,
                &sound.samples,
                sound.rate,
                sound.channels,
                0,
                0,
            ) {
                continue;
            }
            let audio = audio.get_or_insert_with(|| {
                let root = horizon_assets::resource_source::ResourceSource::directory(
                    vanilla.to_path_buf(),
                );
                Audio::with_device(&root, &settings.sound_device)
            });
            let mut volumes = settings.volumes;
            volumes[0] = 1.0;
            horizon_client::settings::set_source_volumes(volumes);
            audio.master = settings.master_volume;
            audio.play_mod_pcm(
                &sound.play,
                pcm_floats(&sound.samples),
                sound.rate,
                sound.channels,
                0,
                0,
            );
        }
    }
}

impl Game<'_> {
    /// `LoadingOverlay.extractRenderState`, before anything of the overlay is drawn.
    fn native_loading_overlay_render(call: mod_api::__private::LoadingOverlayRenderCall<'_>) {
        Self::fire_loading_overlay_render(call);
    }

    /// [`LoadingOverlayFrame::ask`] in the game: its sounds start with the next audio update.
    pub(in crate::game) fn loading_overlay_frame(
        &self,
        phase: LoadingOverlayPhase,
        batch: &HudBatch,
        done: f32,
    ) -> LoadingOverlayFrame {
        let mut frame = LoadingOverlayFrame::ask(phase, batch, done);
        for sound in frame.sounds.drain(..) {
            self.play_local_pcm(
                &sound.play,
                &sound.samples,
                sound.rate,
                sound.channels,
                0,
                0,
            );
        }
        frame
    }
}
