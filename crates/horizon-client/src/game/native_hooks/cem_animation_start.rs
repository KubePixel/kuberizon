use super::*;

impl Game<'_> {
    /// Asks the mods before a custom entity model's animation: they write the parts vanilla
    /// posed, answer their registered variables, choose the vanilla model or leave the pack's
    /// expressions out.
    pub(in crate::game) fn native_cem_animation_start(
        &self,
        call: mod_api::__private::CemAnimationStartCall<'_>,
    ) {
        self.fire_cem_animation_start(call);
    }
}
