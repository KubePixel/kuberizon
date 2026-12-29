//! The `extract_entity_render_state` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A render state modifier for entities (the modifiers a mod registers with NeoForge's
    /// `RegisterRenderStateModifiersEvent`): asked once a frame for each living entity a mod's
    /// render hook, entity renderer or entity layer is about to draw, with the entity's extracted
    /// `entity` state. A mod sets its own data on `data` (`RenderData::set`), which that entity's
    /// draws read in the same frame through `BlockEntityDrawContext::render_data`. Client-only,
    /// noncancellable; nothing is built when no mod listens. Mod block entities have
    /// `extract_block_entity_render_state`.
    ///
    /// It is also asked for each leashed mob and boat (a boat's `living` is none) before its
    /// vanilla lead is drawn: set `hide_leash` to clear the entity's `leashStates` (`EntityRenderState.leashStates = null`), so this
    /// frame draws no vanilla lead from it, as a mod that draws its own rope does. Its fence
    /// knot, an entity of its own, still draws.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "RegisterRenderStateModifiersEvent",
        cancellable = false
    )]
    fn extract_entity_render_state();
}
