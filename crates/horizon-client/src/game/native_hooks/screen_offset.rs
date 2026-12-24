use super::*;

impl Game<'_> {
    /// How far the mods move the open screen `screen` this frame, in GUI pixels.
    pub(in crate::game) fn native_screen_offset(
        &self,
        call: mod_api::__private::ScreenOffsetCall<'_>,
    ) {
        self.fire_screen_offset(call);
    }
}
