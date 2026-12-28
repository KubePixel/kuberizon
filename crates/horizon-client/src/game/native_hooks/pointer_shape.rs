use super::*;

impl Game<'_> {
    /// The pointer's shape after this frame, which a mod may change.
    pub(in crate::game) fn native_pointer_shape(
        &self,
        call: mod_api::__private::PointerShapeCall<'_>,
    ) {
        self.fire_pointer_shape(call);
    }
    /// `ClientHost::set_cursor_image`.
    pub(in crate::game) fn set_cursor_image(
        &mut self,
        shape: mod_api::PointerShape,
        image: Option<&mod_api::CursorImage>,
    ) -> bool {
        self.native_window() && self.cursor_images.set(shape, image)
    }
}
