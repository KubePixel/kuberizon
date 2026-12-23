use super::*;

impl Game<'_> {
    /// `maxUpStep` of `boat`, as the mods answer it.
    pub(in crate::game) fn native_boat_step_height(
        &self,
        boat: mod_api::EntityRef,
        step: &mut f32,
    ) {
        self.fire_boat_step_height(boat, step);
    }
}
