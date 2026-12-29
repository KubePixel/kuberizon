use super::*;

impl Game<'_> {
    pub(in crate::game) fn native_first_person_arm_rotation(
        &self,
        call: mod_api::__private::FirstPersonArmRotationCall<'_>,
    ) {
        self.fire_first_person_arm_rotation(call);
    }

    /// The empty first-person arm's rotation: vanilla's, or what the mods made of it.
    pub(in crate::game) fn first_person_arm_turn(&self, left: bool) -> [f32; 3] {
        let vanilla = [0.0, 0.0, if left { -0.1 } else { 0.1 }];
        let mut rotation = vanilla;
        self.native_first_person_arm_rotation(mod_api::__private::FirstPersonArmRotationCall {
            left,
            rotation: &mut rotation,
        });
        if rotation.iter().all(|r| r.is_finite()) {
            rotation
        } else {
            vanilla
        }
    }
}
