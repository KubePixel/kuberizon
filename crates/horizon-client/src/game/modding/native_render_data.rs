//! Render data mods attach to a frame's render states (`IRenderStateExtension`): the level's, set
//! by `extract_level_render_state` (`ExtractLevelRenderStateEvent`), and each drawn entity's, set
//! by `extract_entity_render_state` (`RegisterRenderStateModifiersEvent`), and each submitted mod
//! block entity's, set by `extract_block_entity_render_state` (Fabric's `FabricRenderState` on
//! `BlockEntityRenderState`) and kept on its draw, all read back by the draws of the same frame
//! through `BlockEntityDrawContext::render_data` and `level_render_data`. Nothing is extracted or
//! stored while no mod listens.
use super::{
    Game, native_block_entity_draw::BlockEntityDraw, native_mob_draw::entity_render_state,
};
use crate::game::boats::Boat;
use horizon_client::{
    fast_hash::FxHashMap,
    mobs::{Mob, living::wrap},
};
use mod_api::{EntityRenderState, HookId, RenderData, RenderValue};
use std::cell::RefCell;

#[derive(Default)]
struct Store {
    level: RenderData,
    entities: FxHashMap<u32, RenderData>,
    /// The entities whose vanilla lead a modifier hid this frame (`hide_leash`).
    hidden_leashes: Vec<u32>,
    entity_listened: bool,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

/// Starts a frame's entity extraction: forgets the last frame's entity data and asks whether a
/// modifier listens.
pub(in crate::game) fn begin_entity_frame() {
    let listened = mod_api::__private::listened(HookId::ExtractEntityRenderState);
    STORE.with_borrow_mut(|s| {
        s.entities.clear();
        s.hidden_leashes.clear();
        s.entity_listened = listened;
    });
}

impl Game<'_> {
    /// Extracts the level's render data for a frame (`ExtractLevelRenderStateEvent`), before any
    /// of it is drawn.
    pub(in crate::game) fn extract_level_render_state(&self, camera: [f64; 3], alpha: f32) {
        let mut data = RenderData::default();
        if mod_api::__private::listened(HookId::ExtractLevelRenderState) {
            let view = mod_api::WorldRenderView::new(camera, alpha, self.world.game_time);
            self.native_extract_level_render_state(&view, &mut data);
        }
        STORE.with_borrow_mut(|s| s.level = data);
    }

    /// Runs the entity modifiers once a frame for `mob`, told as entity `id`, before a mod's hook,
    /// renderer or layer draws it.
    pub(in crate::game) fn extract_entity_render_data(&self, mob: &Mob, id: u32, partial: f32) {
        self.extract_render_data(id, || entity_render_state(mob, id, partial));
    }

    fn extract_render_data(&self, id: u32, state: impl FnOnce() -> EntityRenderState) {
        let pending = STORE.with_borrow(|s| s.entity_listened && !s.entities.contains_key(&id));
        if !pending {
            return;
        }
        let mut data = RenderData::default();
        let mut hide_leash = false;
        self.native_extract_entity_render_state(&state(), &mut data, &mut hide_leash);
        STORE.with_borrow_mut(|s| {
            s.entities.insert(id, data);
            if hide_leash {
                s.hidden_leashes.push(id);
            }
        });
    }
    /// Whether a modifier cleared `mob`'s `leashStates` this frame: its vanilla lead isn't drawn.
    pub(in crate::game) fn leash_hidden(&self, mob: &Mob, partial: f32) -> bool {
        self.extract_entity_render_data(mob, mob.id, partial);
        STORE.with_borrow(|s| s.hidden_leashes.contains(&mob.id))
    }
    /// [`Self::leash_hidden`] for a boat (an `AbstractBoat` is `Leashable` too).
    pub(in crate::game) fn boat_leash_hidden(&self, boat: &Boat, partial: f32) -> bool {
        self.extract_render_data(boat.id, || {
            mod_api::__private::built::EntityRenderState {
                id: boat.id,
                partial,
                age: boat.tick_count as f32 + partial,
                yaw: boat.previous_yaw + wrap(boat.yaw - boat.previous_yaw) * partial,
                pitch: boat.pitch,
                living: None,
            }
            .into()
        });
        STORE.with_borrow(|s| s.hidden_leashes.contains(&boat.id))
    }

    /// The render data of the mod block entity at `pos` for the draw about to submit it
    /// (`FabricRenderState` on `BlockEntityRenderState`); empty while no mod listens.
    pub(in crate::game) fn extract_block_entity_render_data(
        &self,
        pos: [i32; 3],
        block: &str,
        state: horizon_world::registry::BlockStateId,
        entity: &horizon_client::containers::ModBlockEntity,
    ) -> RenderData {
        use crate::game::api_values::TryIntoApi;
        let mut data = RenderData::default();
        if mod_api::__private::listened(HookId::ExtractBlockEntityRenderState)
            && let Ok(api) = entity.try_into_api()
        {
            self.native_extract_block_entity_render_state(pos, block, state, &api, &mut data);
        }
        data
    }

    pub(super) fn native_draw_render_data(
        &self,
        draw: &BlockEntityDraw,
        key: &str,
    ) -> Option<RenderValue> {
        let Some(id) = draw.subject() else {
            return draw.block_entity_data().raw(key).cloned();
        };
        STORE.with_borrow(|s| s.entities.get(&id)?.raw(key).cloned())
    }

    pub(super) fn native_draw_level_render_data(
        &self,
        _draw: &BlockEntityDraw,
        key: &str,
    ) -> Option<RenderValue> {
        STORE.with_borrow(|s| s.level.raw(key).cloned())
    }
}
