use super::*;

impl Game<'_> {
    /// The yaw an item `entity` holds turns by, as the mods leave it.
    pub(in crate::game) fn compass_yaw(&self, entity: u32, own: f32) -> f32 {
        let mut yaw = own;
        self.native_compass_angle(mod_api::__private::CompassAngleCall {
            entity,
            yaw: &mut yaw,
        });
        if yaw.is_finite() { yaw } else { own }
    }

    /// `CompassAngleState.getWrappedVisualRotationY` of an item's owner.
    pub(in crate::game) fn native_compass_angle(
        &self,
        call: mod_api::__private::CompassAngleCall<'_>,
    ) {
        self.fire_compass_angle(call);
    }
}
