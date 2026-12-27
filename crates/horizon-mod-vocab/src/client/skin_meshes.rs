//! What a mod draws in place of parts of the player models and heads that wear one skin
//! (`ClientRenderClientHost::set_skin_meshes`): a skin's outer layer in 3D.

use super::{model_layers::ModelPolygon, posed_parts::HumanoidPart};

/// The most faces the meshes of one skin hold together.
pub const SKIN_MESH_POLYGONS: usize = 16_384;

/// The faces drawn in place of the cubes of some parts, for every player model that wears a skin
/// (`ClientRenderClientHost::set_skin_meshes`). Faces are in texels in the part's own frame, as
/// `ModelPart::polygons` holds them, their coordinates 0 to 1 over the skin.
#[derive(Clone, Debug, Default, PartialEq, horizon_mod_api_macros::Wire)]
#[non_exhaustive]
pub struct SkinMeshes {
    /// The player model's parts and their faces; a part left out keeps its cubes.
    pub parts: Vec<(HumanoidPart, Vec<ModelPolygon>)>,
    /// The hat of a player head (`SkullModel.createHumanoidHeadLayer`'s, whose box is 0.25 texels
    /// larger than the head's where the player model's is 0.5); None keeps its cube.
    pub skull_hat: Option<Vec<ModelPolygon>>,
}

impl SkinMeshes {
    /// Meshes for `parts` of the player model, a player head left as it is.
    pub fn new(parts: Vec<(HumanoidPart, Vec<ModelPolygon>)>) -> Self {
        Self {
            parts,
            skull_hat: None,
        }
    }

    /// The faces of all its meshes.
    pub fn polygons(&self) -> impl Iterator<Item = &ModelPolygon> {
        self.parts
            .iter()
            .flat_map(|(_, mesh)| mesh)
            .chain(self.skull_hat.iter().flatten())
    }
}
