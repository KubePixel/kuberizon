use super::*;

impl Game<'_> {
    /// A vanilla entity is about to be drawn (`EntityRenderDispatcher.submit`): a mod poses it,
    /// moves it, leaves it out or draws its own (`Game::entity_draw` asks, and applies it).
    pub(in crate::game) fn native_entity_draw(&self, call: EntityDrawCall<'_>) {
        self.fire_entity_draw(call);
    }
}
