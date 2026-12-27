//! States a client mod hides from the mesher (`native_block_render_visibility`): ore
//! scanners, builder cutaways, cinematic shots. The answer is per state and resolved here, so
//! meshing reads one table and never a mod.

use super::{BlockStateId, Game};
use std::sync::Arc;

/// The block-part hooks the tick-end pass of the model data store asks per position, beside
/// `block_state_model_data`.
pub(super) const POSITIONAL_HOOKS: [mod_api::HookId; 3] = [
    mod_api::HookId::ShouldDisplayFluidOverlayAt,
    mod_api::HookId::ShouldHideAdjacentFluidFaceAt,
    mod_api::HookId::BlockDynamicTintValues,
];

/// Whether any part answers a positional hook.
pub(super) fn positional_hooked() -> bool {
    POSITIONAL_HOOKS
        .iter()
        .any(|&hook| mod_api::__private::has_scoped_hook(hook))
}

impl Game<'_> {
    /// `ClientRenderClientHost::set_block_render_hidden`.
    pub(super) fn set_block_render_hidden(&mut self, [x, y, z]: [i32; 3], hidden: bool) -> bool {
        self.world.set_block_render_hidden((x, y, z), hidden)
    }
    /// `ClientHost::rebuild_terrain`: `LevelRenderer.allChanged`, as F3+A.
    pub(super) fn rebuild_terrain(&mut self) {
        self.all_sections_changed();
    }
    /// Asks `native_block_render_visibility` again for every state, and the fluid-face parts
    /// for every state and fluid (`resolve_part_tables`), and, when the answers differ from
    /// those in use, remeshes every loaded section with them. Call it when your answer changes (a toggle key, a scan
    /// finishing) and once when the player joins, not every frame: a rebuild takes the workers a
    /// few seconds. With no part answering, nothing is asked and the mesher keeps its no-mod path.
    pub(super) fn refresh_render_visibility(&mut self) {
        let asked = mod_api::__private::has_scoped_hook(mod_api::HookId::BlockRenderVisibility);
        let mut hidden: Arc<[bool]> = if asked {
            (0..self.pack.assets.registry.len())
                .map(|state| {
                    let mut hidden = false;
                    self.native_block_render_visibility(BlockStateId(state as u32), &mut hidden);
                    hidden
                })
                .collect()
        } else {
            Arc::from([])
        };
        // A table that hides nothing is no table at all.
        if !hidden.contains(&true) {
            hidden = Arc::from([]);
        }
        // The states a write or chunk load queues for the tick-end pass of the model data store.
        let positional: Arc<[bool]> = if positional_hooked() {
            (0..self.pack.assets.registry.len())
                .map(|state| {
                    POSITIONAL_HOOKS.iter().any(|&hook| {
                        crate::game::api_values::block_state::block_listens(
                            hook,
                            BlockStateId(state as u32),
                        )
                    })
                })
                .collect()
        } else {
            Arc::from([])
        };
        self.world.positional = positional;
        self.world.shape_states =
            if mod_api::__private::has_scoped_hook(mod_api::HookId::BlockShape) {
                (0..self.pack.assets.registry.len())
                    .map(|state| {
                        crate::game::api_values::block_state::block_listens(
                            mod_api::HookId::BlockShape,
                            BlockStateId(state as u32),
                        )
                    })
                    .collect()
            } else {
                Arc::from([])
            };
        let part_tables = self.resolve_part_tables();
        if hidden == self.pack.context.hidden_states
            && part_tables == *self.pack.context.part_tables
        {
            return;
        }
        let old = &self.pack.context;
        self.pack.context = Arc::new(horizon_client::streaming::WorkerContext {
            assets: old.assets.clone(),
            render: old.render.clone(),
            tables: old.tables.clone(),
            biomes: old.biomes.clone(),
            light: old.light.clone(),
            hidden_states: hidden,
            part_tables: Arc::new(part_tables),
        });
        let context = self.worker_context();
        self.streaming.reload_resources(&mut self.world, context);
    }
}
