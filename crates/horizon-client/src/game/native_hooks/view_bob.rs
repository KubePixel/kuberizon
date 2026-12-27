use super::*;

impl Game<'_> {
    /// The walking bob `GameRenderer.bobView` is about to draw, `strength` times vanilla's.
    pub(in crate::game) fn native_view_bob(&self, call: mod_api::__private::ViewBobCall<'_>) {
        self.fire_view_bob(call);
    }
}
