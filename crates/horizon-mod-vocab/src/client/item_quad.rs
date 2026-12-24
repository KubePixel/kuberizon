//! A quad of an item about to be drawn, as `held_item_draw` shows it.

/// One quad of an item's resolved model, its display transform applied.
#[derive(Clone, Copy, Debug, PartialEq, horizon_mod_api_macros::Wire)]
// exhaustive: a quad is its corners
pub struct ItemQuad {
    /// Its corners, in blocks, counter-clockwise seen from the front.
    pub corners: [[f32; 3]; 4],
}

/// Who holds an item a mod draws, which its model asks: `using_item`, `use_duration`,
/// `crossbow/pull`, `fishing_rod/cast`, `compass` and the rest read the holder
/// (`ItemModelResolver.updateForLiving`).
#[derive(Clone, Copy, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct ItemHolder {
    /// The entity that holds it.
    pub entity: crate::LivingRef,
    /// The hand it is in: the stack is in use while the holder uses the item of this hand.
    pub hand: crate::Hand,
    /// Ticks the stack counts as used for, whatever the holder does (an animation of the mod's
    /// own); none for what the holder really does.
    pub ticks_using: Option<i32>,
}
impl ItemHolder {
    /// `entity` holding the stack in `hand`, used as `entity` uses it.
    pub fn new(entity: crate::LivingRef, hand: crate::Hand) -> Self {
        Self {
            entity,
            hand,
            ticks_using: None,
        }
    }
    /// The same holder, `ticks` into using the stack.
    pub fn ticks_using(self, ticks: i32) -> Self {
        Self {
            ticks_using: Some(ticks),
            ..self
        }
    }
}

/// One quad of an item's resolved model with its look
/// ([`BlockEntityDrawContext::item_quads`](crate::BlockEntityDrawContext::item_quads)): move its
/// corners and draw it with
/// [`BlockEntityDrawContext::item_quad`](crate::BlockEntityDrawContext::item_quad).
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct ItemModelQuad {
    /// Its corners in blocks, its display transform applied, counter-clockwise seen from the front.
    pub corners: [[f32; 3]; 4],
    /// Its texture as `quad` names one: `item/water_bucket`, `mymod:item/gem`.
    pub sprite: String,
    /// Each corner's place in the sprite, in texels of 16 per side.
    pub uv: [[f32; 2]; 4],
    /// The colour the texture is multiplied by, `0xAARRGGBB`.
    pub tint: u32,
    /// The least block and sky light it shows, 0 to 15 each (`light_emission`).
    pub light: [u8; 2],
    /// It shows the enchantment glint.
    pub glint: bool,
    /// Its texture is blended (`Sheets.translucentItemSheet`) rather than cut out.
    pub translucent: bool,
    /// The layer of the item's model it is of (`ItemStackRenderState.LayerRenderState`), from 0.
    pub layer: u16,
    /// That layer's transform, by columns (`transform[3]` moves): its display transform and its
    /// own (`LayerRenderState.applyTransform`), which `corners` have applied. Its inverse takes
    /// them back to the model's space, blocks from 0 to 1.
    pub transform: [[f32; 4]; 4],
}
impl ItemModelQuad {
    /// Create a quad for the game.
    // hidden: a game-side helper, not part of the mod surface
    #[doc(hidden)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        corners: [[f32; 3]; 4],
        sprite: String,
        uv: [[f32; 2]; 4],
        tint: u32,
        light: [u8; 2],
        glint: bool,
        translucent: bool,
        layer: u16,
        transform: [[f32; 4]; 4],
    ) -> Self {
        Self {
            corners,
            sprite,
            uv,
            tint,
            light,
            glint,
            translucent,
            layer,
            transform,
        }
    }
}

/// How [`BlockEntityDrawContext::sprite_quad`](crate::BlockEntityDrawContext::sprite_quad) lays its
/// colour over what is behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum SpriteBlend {
    /// By its alpha (`BlendFunction.TRANSLUCENT`).
    Alpha,
    /// Added, times its alpha (`BlendFunction(SRC_ALPHA, ONE)`, `BlendFunction.LIGHTNING`): a glow,
    /// which never darkens.
    Additive,
}
