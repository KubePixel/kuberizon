//! Client presentation values for the branded loading overlay.
#[cfg(doc)]
use crate::DrawContext;
use crate::SoundPlay;

/// Why the branded loading overlay is on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum LoadingOverlayPhase {
    /// Startup after the branded graphics and native listeners are available.
    Startup,
    /// Applying a resource-pack reload in the game.
    Reload,
    /// A client mod's temporary style preview; no resources are reloaded.
    Preview,
}

/// How to draw the two halves of the branded logo with their original positions and UVs.
// exhaustive: the renderer handles the complete set of logo draw modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
pub enum LoadingOverlayLogo {
    /// Draw the stock logo as vanilla does (`RenderPipelines.MOJANG_LOGO`): its color, scaled by
    /// its alpha, added to the background.
    Original,
    /// Skip the logo, leaving the background visible.
    Hidden,
    /// Multiply the logo by an ARGB tint and draw it with normal alpha blending; `0xFFFFFFFF`
    /// keeps its colors, for a logo that is not white.
    Tint(u32),
    /// Draw the original logo twice: subtract the first color, then add the second.
    /// Each ARGB value is scaled by the logo texel and its alpha; zero alpha skips that pass.
    ChannelDeltas {
        /// ARGB channel differences to subtract from the background.
        darken: u32,
        /// ARGB channel differences to add to the background.
        lighten: u32,
    },
}

/// The colors and logo returned by the loading overlay presentation hook. Colors are ARGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct LoadingOverlayStyle {
    /// Full-screen background color.
    pub background: u32,
    /// Interior track color, or `None` to leave it transparent.
    pub bar_background: Option<u32>,
    /// Color of the completed part of the progress bar.
    pub bar_fill: u32,
    /// Progress bar border color.
    pub bar_border: u32,
    /// Control over the logo's original blits.
    pub logo: LoadingOverlayLogo,
}

impl LoadingOverlayStyle {
    /// The original logo and progress bar over `background`.
    pub const fn new(background: u32) -> Self {
        Self {
            background,
            bar_background: None,
            bar_fill: u32::MAX,
            bar_border: u32::MAX,
            logo: LoadingOverlayLogo::Original,
        }
    }
}

/// Part of a texture stretched over the loading overlay, for `loading_overlay_render`.
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct LoadingOverlayQuad {
    /// `ns:textures/<path>.png` (or `ns:<path>`), as [`DrawContext::texture`] takes it: a file of
    /// the mod's or of a selected pack, loaded on first use. One that isn't there draws nothing.
    pub texture: String,
    /// `[x, y, w, h]` in the texture's own pixels.
    pub src: [f32; 4],
    /// `[x, y, w, h]` in GUI pixels.
    pub dst: [f32; 4],
    /// The colour every texel is multiplied by, ARGB: `0x80FFFFFF` draws it half transparent.
    pub argb: u32,
    /// Draw it right over the background, under the logo and the bar, instead of over them.
    pub behind: bool,
}

impl LoadingOverlayQuad {
    /// Part `src` of `texture` stretched into `dst`, untinted.
    pub fn new(texture: &str, src: [f32; 4], dst: [f32; 4]) -> Self {
        Self {
            texture: texture.to_owned(),
            src,
            dst,
            argb: u32::MAX,
            behind: false,
        }
    }
}

/// Samples to play with the loading overlay, for `loading_overlay_render`.
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct LoadingOverlaySound {
    /// How they play: the source's volume slider, volume and pitch, as for
    /// `ClientHost::play_local_pcm`, whose limits hold here too.
    pub play: SoundPlay,
    /// Signed 16-bit PCM, interleaved.
    pub samples: Vec<i16>,
    /// Frames a second, 8000 to 192000.
    pub rate: u32,
    /// 1 or 2.
    pub channels: u16,
}

impl LoadingOverlaySound {
    /// `samples` played as `play` says.
    pub fn new(play: SoundPlay, samples: Vec<i16>, rate: u32, channels: u16) -> Self {
        Self {
            play,
            samples,
            rate,
            channels,
        }
    }
}
