use super::*;
use horizon_client::hud::HudAtlas;
use horizon_client::level_loading;
use loading_overlay_render::LoadingOverlayFrame;
use mod_api::{LoadingOverlayPhase, LoadingOverlayStyle};

impl Game<'_> {
    /// A branded loading overlay is about to paint its background, bar and logo.
    pub(in crate::game) fn native_loading_overlay_style(
        phase: LoadingOverlayPhase,
        progress: f32,
        style: &mut LoadingOverlayStyle,
    ) {
        Self::fire_loading_overlay_style(phase, progress, style);
    }

    pub(in crate::game) fn draw_native_loading_overlay(
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        line: &str,
        dark: bool,
        frame: &LoadingOverlayFrame,
    ) {
        let mut style = level_loading::stock_style(dark);
        Self::native_loading_overlay_style(frame.phase, frame.progress, &mut style);
        let start = batch.vertices.len();
        let behind = |batch: &mut HudBatch| frame.draw_quads(batch, atlas, true);
        let progress = frame.progress;
        level_loading::draw_loading_overlay_with_style(
            batch, atlas, line, progress, &style, behind,
        );
        frame.draw_quads(batch, atlas, false);
        fade_vertices(&mut batch.vertices[start..], frame.alpha);
    }
}
