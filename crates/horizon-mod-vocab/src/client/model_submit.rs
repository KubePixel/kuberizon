//! One model draw of a vanilla entity, as a mod's `render_entity_models` may change it before the
//! entity pass draws it: the texture, the colour, the render type, an emissive pass, or none at
//! all (vanilla's `SubmitNodeCollection.submitModel`, drawn by `ModelFeatureRenderer`).

/// How a [`ModelSubmit`] draws, among the render types Horizon's entity pass has for models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub enum ModelRenderType {
    /// Lit by the world and opaque, clear texels cut out (`RenderTypes.entityCutout`).
    Cutout,
    /// Lit by the world and blended by the colour's and texture's alpha
    /// (`RenderTypes.entityTranslucent`): set it with an alpha below 255 to fade a model.
    Translucent,
    /// Full bright and blended, unlit by the world (`RenderTypes.eyes`).
    Eyes,
}

/// One part of a model that lists its parts (`ModelPart`), itself without its children.
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct ModelPartDraw {
    /// Its name in the model (`outer_glass`). One the model lacks is ignored.
    pub name: String,
    /// Whether it draws. Its children keep their own answer (`ModelPart.skipDraw`).
    pub visible: bool,
    /// The colour it is multiplied by, over the submit's, `0xAARRGGBB`. An alpha below 255 shows
    /// only in a blended render type ([`ModelRenderType::Translucent`]).
    pub color: u32,
}

impl ModelPartDraw {
    /// Part `name`, drawn or not, in the submit's own colour.
    pub fn new(name: impl Into<String>, visible: bool) -> Self {
        Self {
            name: name.into(),
            visible,
            color: 0xFFFF_FFFF,
        }
    }
}

/// One model of an entity the entity pass is about to draw (`SubmitNodeCollection.submitModel`):
/// its body or one of its layers. The game fills it as vanilla draws it; a mod changes the
/// fields it wants. Left as they are, nothing about the draw changes.
#[derive(Clone, Debug, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct ModelSubmit {
    /// The model layer drawn, as `ModelLayerLocation` names it (`minecraft:zombie#main`,
    /// `minecraft:creeper#armor`). Read only: a changed value is ignored.
    pub layer: String,
    /// The atlas sprite drawn on it: vanilla's `entity/zombie/zombie`, or a content mod's
    /// `mymod:entity/zombie_variant`. Left as it is, the packs' random entity textures and
    /// blinking still apply; a sprite the atlas lacks draws vanilla's.
    pub texture: String,
    /// The colour the texture is multiplied by, `0xAARRGGBB`.
    pub color: u32,
    /// How it draws.
    pub render_type: ModelRenderType,
    /// A sprite drawn once more over the model, full bright, in the same colour (an emissive
    /// texture, as Entity Texture Features' `_e` files). None draws no extra pass; a sprite the
    /// atlas lacks is left out.
    pub emissive: Option<String>,
    /// True leaves this model out of this frame's draw; the entity's other models still draw.
    pub canceled: bool,
    /// The model's parts, each to hide or colour on its own: an end crystal's `base`,
    /// `outer_glass`, `inner_glass` and `cube` (its core). Empty for every other model, whose
    /// parts are not read; a part taken out of the list is not drawn.
    pub parts: Vec<ModelPartDraw>,
}

impl ModelSubmit {
    /// A submit of `layer` with `texture`, as the game fills it before the mods see it.
    pub fn new(
        layer: impl Into<String>,
        texture: impl Into<String>,
        color: u32,
        render_type: ModelRenderType,
    ) -> Self {
        Self {
            layer: layer.into(),
            texture: texture.into(),
            color,
            render_type,
            emissive: None,
            canceled: false,
            parts: Vec::new(),
        }
    }
}
