//! The world list's rows as native mods see them.
use super::WorldEntry;
use crate::hud::HudBatch;
use crate::text::Text;

/// One world at its actual position in this frame's list.
#[doc(hidden)]
pub struct WorldRow<'a> {
    pub world: &'a WorldEntry,
    pub rect: [f32; 4],
    pub visible_rect: [f32; 4],
    pub mouse: Option<[f32; 2]>,
}

/// Paint a world's row and optionally return its hover tooltip lines.
#[doc(hidden)]
pub type DecorateWorldRow<'a> = dyn FnMut(WorldRow<'_>, &mut HudBatch) -> Vec<Text> + 'a;
