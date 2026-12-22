//! A quad of an item about to be drawn, as `held_item_draw` shows it.

/// One quad of an item's resolved model, its display transform applied.
#[derive(Clone, Copy, Debug, PartialEq, horizon_mod_api_macros::Wire)]
// exhaustive: a quad is its corners
pub struct ItemQuad {
    /// Its corners, in blocks, counter-clockwise seen from the front.
    pub corners: [[f32; 3]; 4],
}
