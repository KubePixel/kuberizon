use super::*;

impl Game<'_> {
    /// What mods draw under this view's sun, moon and stars.
    pub(in crate::game) fn native_render_sky_backdrop(
        &self,
        view: &mod_api::WorldRenderView,
        draw: &mut horizon_client::world_geometry::WorldGeometry,
    ) {
        self.fire_render_sky_backdrop(view, draw);
    }
}
