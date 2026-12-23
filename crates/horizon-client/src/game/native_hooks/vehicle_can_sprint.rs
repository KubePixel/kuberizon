use super::*;

impl Game<'_> {
    /// `LocalPlayer.vehicleCanSprint`'s `canSprint`, as the mods answer it.
    pub(in crate::game) fn native_vehicle_can_sprint(
        &self,
        vehicle: mod_api::EntityRef,
        can_sprint: &mut bool,
    ) {
        self.fire_vehicle_can_sprint(vehicle, can_sprint);
    }
}
