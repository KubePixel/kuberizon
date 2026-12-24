use super::*;
use crate::game::api_values::TryIntoEngine;
use horizon_core::geometry::{Aabb, Vec3};

impl Game<'_> {
    /// `Entity.isPickable` of a general entity, as its type's parts answer it.
    pub(in crate::game) fn native_entity_pickable(
        &self,
        kind: &str,
        entity: mod_api::EntityRef,
        pickable: &mut bool,
    ) {
        self.fire_entity_pickable(kind, entity, pickable);
    }
    /// `Entity.canBeCollidedWith` of a general entity, as its type's parts answer it.
    pub(in crate::game) fn native_entity_solid(
        &self,
        kind: &str,
        entity: mod_api::EntityRef,
        solid: &mut bool,
    ) {
        self.fire_entity_solid(kind, entity, solid);
    }
    /// `Entity.getPickResult` of a general entity, as its type's parts answer it.
    pub(in crate::game) fn native_entity_pick_result(
        &self,
        call: mod_api::__private::EntityPickResultCall<'_>,
    ) {
        self.fire_entity_pick_result(call);
    }

    /// The item a general entity `id` gives the pick key; a stack the game cannot hold is none.
    pub(in crate::game) fn general_pick_result(&self, id: u32) -> Option<ItemStack> {
        let (kind, entity) = (self.general_kind(id)?, self.entity(id)?);
        let mut item = None;
        self.native_entity_pick_result(mod_api::__private::EntityPickResultCall {
            kind,
            entity,
            item: &mut item,
        });
        item?.try_into_engine(self.items()).ok()
    }

    /// The general entities of the level (a client's, of those it was shown): id, type and place.
    fn general_places(&self) -> impl Iterator<Item = (u32, usize, Vec3)> {
        let rows = self.resident_entities.general.rows.iter();
        rows.map(|r| (r.id, r.type_slot, r.position))
            .chain(self.remote_general_poses().map(|(id, pose)| {
                let [x, y, z] = pose.position;
                (id as u32, pose.slot, Vec3::new(x, y, z))
            }))
    }
    /// The type of the general entity `id`.
    pub(in crate::game) fn general_kind(&self, id: u32) -> Option<&'static str> {
        let (_, slot, _) = self.general_places().find(|p| p.0 == id)?;
        Some(crate::game::general::general_type_catalog().key(slot))
    }
    fn general_boxes(
        &self,
        hook: mod_api::HookId,
        name: &'static str,
        ask: impl Fn(&Self, &str, mod_api::EntityRef, &mut bool),
    ) -> Vec<(u32, Aabb, Vec3)> {
        if !mod_api::__private::has_part_hook(hook) {
            return Vec::new();
        }
        let catalog = crate::game::general::general_type_catalog();
        let mut boxes = Vec::new();
        for (id, slot, at) in self.general_places() {
            let kind = catalog.key(slot);
            let mut answer = false;
            if mod_api::__private::entity_part_hooked(hook, name, kind)
                && let Some(entity) = self.entity(id)
            {
                ask(self, kind, entity, &mut answer);
            }
            if answer {
                let (width, height) = catalog.dimensions(slot);
                let half = width / 2.0;
                let bounds = Aabb::new(
                    Vec3::new(at.x - half, at.y, at.z - half),
                    Vec3::new(at.x + half, at.y + height, at.z + half),
                );
                boxes.push((id, bounds, at));
            }
        }
        boxes
    }
    /// The general entities a mod makes pickable, with their boxes and places.
    pub(in crate::game) fn pickable_general(&self) -> Vec<(u32, Aabb, Vec3)> {
        self.general_boxes(
            mod_api::HookId::EntityPickable,
            "entity_pickable",
            Self::native_entity_pickable,
        )
    }
    /// The general entities a mod makes solid, with their boxes.
    pub(in crate::game) fn solid_general(&self) -> impl Iterator<Item = (u32, Aabb)> + use<> {
        self.general_boxes(
            mod_api::HookId::EntitySolid,
            "entity_solid",
            Self::native_entity_solid,
        )
        .into_iter()
        .map(|(id, bounds, _)| (id, bounds))
    }
}
