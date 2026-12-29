use super::*;

impl Game<'_> {
    /// `first_person_hud`: the mods' say on the crosshair and the scope.
    pub(in crate::game) fn native_first_person_hud(
        &self,
        call: mod_api::__private::FirstPersonHudCall<'_>,
    ) {
        self.fire_first_person_hud(call);
    }

    /// Whether the crosshair and the spyglass's scope show for this camera.
    pub(in crate::game) fn first_person_hud(&self) -> (bool, bool) {
        let first = self.camera_type.is_first_person();
        let (mut crosshair, mut scope) = (first, first);
        self.native_first_person_hud(mod_api::__private::FirstPersonHudCall {
            crosshair: &mut crosshair,
            scope: &mut scope,
        });
        (crosshair, scope)
    }
}
