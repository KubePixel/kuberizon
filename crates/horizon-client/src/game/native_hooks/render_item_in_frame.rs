use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// Before a visible item frame's item or map is drawn. Cancel hides the item, not the frame.
    pub(in crate::game) fn native_render_item_in_frame(
        &self,
        call: mod_api::__private::RenderItemInFrameCall<'_>,
    ) {
        self.fire_render_item_in_frame(call);
    }
}
