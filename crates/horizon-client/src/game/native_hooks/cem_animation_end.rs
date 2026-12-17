use super::*;

impl Game<'_> {
    /// Tells the mods a custom entity model animated: they write the parts it left.
    pub(in crate::game) fn native_cem_animation_end(
        &self,
        call: mod_api::__private::CemAnimationEndCall<'_>,
    ) {
        self.fire_cem_animation_end(call);
    }
}
