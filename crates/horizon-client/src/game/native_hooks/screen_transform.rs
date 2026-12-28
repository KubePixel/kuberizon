use super::*;

impl Game<'_> {
    /// How the mods pose and fade the screen just drawn.
    pub(in crate::game) fn native_screen_transform(
        &self,
        call: mod_api::__private::ScreenTransformCall<'_>,
    ) {
        self.fire_screen_transform(call);
    }
}
