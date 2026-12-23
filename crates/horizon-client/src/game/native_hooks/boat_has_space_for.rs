use super::*;

impl Game<'_> {
    /// `AbstractBoat.hasEnoughSpaceFor(entity)`, as the mods answer it.
    pub(in crate::game) fn native_boat_has_space_for(
        &self,
        boat: mod_api::EntityRef,
        entity: mod_api::EntityRef,
        fits: &mut bool,
    ) {
        self.fire_boat_has_space_for(boat, entity, fits);
    }
}
