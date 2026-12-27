//! `set_skin_meshes`: a mod's faces in place of parts of the player models and heads that wear a
//! skin.
use super::Game;
use horizon_client::block_entity_render::ModelPart;
use horizon_client::mobs::{MobType, Part, Polygon};
use mod_api::{HumanoidPart, SKIN_MESH_POLYGONS, SkinMeshes};
use std::{collections::HashMap, sync::Arc};

/// The most skins that have meshes at once, as many as the engine's own 3D skin layers keep.
const SKINS: usize = 512;

#[derive(Default)]
pub(in crate::game) struct SkinMeshStore {
    skins: HashMap<String, Meshes>,
}

struct Meshes {
    parts: Vec<(HumanoidPart, Vec<Polygon>)>,
    /// The player head's model with the mod's hat.
    skull: Option<Arc<ModelPart>>,
    /// The player models with the parts replaced, wide and slim, built when first worn.
    models: std::cell::RefCell<[Option<Arc<Part>>; 2]>,
}

impl Game<'_> {
    /// Whether the meshes were taken.
    pub(in crate::game) fn set_skin_meshes(
        &mut self,
        skin: &str,
        meshes: Option<SkinMeshes>,
    ) -> bool {
        let store = &mut self.skin_meshes.skins;
        let Some(meshes) = meshes else {
            return store.remove(skin).is_some();
        };
        let finite = meshes.polygons().all(|p| {
            let corner = |v: &mod_api::ModelVertex| [v.pos[0], v.pos[1], v.pos[2], v.u, v.v];
            let mut numbers = p.vertices.iter().flat_map(corner).chain(p.normal);
            numbers.all(f32::is_finite)
        });
        if !finite
            || meshes.polygons().take(SKIN_MESH_POLYGONS + 1).count() > SKIN_MESH_POLYGONS
            || (store.len() >= SKINS && !store.contains_key(skin))
        {
            return false;
        }
        let corners = |p: &mod_api::ModelPolygon| {
            p.vertices.map(|v| [v.pos[0], v.pos[1], v.pos[2], v.u, v.v])
        };
        let skull = meshes.skull_hat.as_ref().and_then(|hat| {
            let hat = hat.iter().map(corners).collect();
            self.pack.item_renderer.player_head_with_hat(hat)
        });
        let parts = meshes.parts.iter().map(|(part, mesh)| {
            let polygon = |p: mod_api::ModelPolygon| Polygon {
                normal: p.normal,
                vertices: corners(&p),
                cull_back: false,
            };
            (*part, mesh.iter().copied().map(polygon).collect())
        });
        let meshes = Meshes {
            parts: parts.collect(),
            skull: skull.map(Arc::new),
            models: Default::default(),
        };
        store.insert(skin.to_owned(), meshes);
        true
    }

    /// The model of `kind` that a player wearing `skin` draws, with a mod's meshes for it.
    pub(in crate::game) fn skin_mesh_model(
        &self,
        kind: &Arc<MobType>,
        skin: &str,
        slim: bool,
    ) -> Option<Arc<Part>> {
        let meshes = self.skin_meshes.skins.get(skin)?;
        if meshes.parts.is_empty() {
            return None;
        }
        let mut models = meshes.models.borrow_mut();
        let model = models[usize::from(slim)].get_or_insert_with(|| {
            let slim = slim.then(|| kind.layer("player_slim#main")).flatten();
            let mut model = Part::clone(slim.unwrap_or(&kind.model));
            for (part, polygons) in &meshes.parts {
                replace(&mut model, part.model_name(), polygons);
            }
            Arc::new(model)
        });
        Some(model.clone())
    }

    /// A player head's model with a mod's hat for `skin`.
    pub(in crate::game) fn skin_mesh_skull(&self, skin: &str) -> Option<Arc<ModelPart>> {
        self.skin_meshes.skins.get(skin)?.skull.clone()
    }
}

/// Gives the part `name` in `part`'s tree `polygons` in place of its cubes.
fn replace(part: &mut Part, name: &str, polygons: &[Polygon]) {
    if part.name == name {
        part.polygons = polygons.to_vec();
        return;
    }
    for child in &mut part.children {
        replace(child, name, polygons);
    }
}
