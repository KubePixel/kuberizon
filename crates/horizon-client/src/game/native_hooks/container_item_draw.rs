use super::*;

impl Game<'_> {
    /// A container screen item about to draw: the mods' offset and scale for it.
    pub(in crate::game) fn native_container_item_draw(
        &self,
        call: mod_api::__private::ContainerItemDrawCall<'_>,
    ) {
        self.fire_container_item_draw(call);
    }
}
