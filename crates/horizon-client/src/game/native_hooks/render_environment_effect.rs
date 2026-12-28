use super::*;

impl Game<'_> {
    /// A claimed environment effect of this frame's view, drawn where vanilla's is.
    pub(in crate::game) fn native_render_environment_effect(
        &self,
        effect: mod_api::EnvironmentEffect,
        view: &mod_api::WorldRenderView,
        draw: &mut horizon_client::world_geometry::WorldGeometry,
    ) {
        self.fire_render_environment_effect(effect, view, draw);
    }
}
