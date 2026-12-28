use super::*;
use crate::game::api_values::TryIntoApi;

impl Game<'_> {
    /// The light a worn trim is drawn in.
    pub(in crate::game) fn native_armor_trim_light(
        &self,
        call: mod_api::__private::ArmorTrimLightCall<'_>,
    ) {
        self.fire_armor_trim_light(call);
    }

    /// The packed light a mod draws the trim of worn `stack` in, None for its wearer's.
    pub(in crate::game) fn armor_trim_light(&self, stack: &ItemStack) -> Option<u32> {
        if !mod_api::__private::listened(mod_api::HookId::ArmorTrimLight) {
            return None;
        }
        let stack = stack.try_into_api().ok()?;
        let mut light = None;
        self.native_armor_trim_light(mod_api::__private::ArmorTrimLightCall {
            stack: &stack,
            light: &mut light,
        });
        light
    }
}
