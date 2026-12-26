use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// `IClientItemExtensions.renderFirstPersonOverlay`. Client-side.
    pub(in crate::game) fn native_first_person_overlay(
        &self,
        call: mod_api::__private::FirstPersonOverlayCall<'_>,
    ) {
        self.fire_first_person_overlay(call);
    }

    /// The parts of the local player's worn and held items draw over a first-person view
    /// (`renderFirstPersonOverlay`), in vanilla's `EquipmentSlot` order.
    pub(in crate::game) fn draw_first_person_overlays(&self, batch: &mut HudBatch) {
        use crate::game::api_values::TryIntoApi;
        if !self.camera_type.is_first_person() || self.scoping() {
            return;
        }
        let worn = [
            (self.inventory[self.selected].as_ref(), "mainhand"),
            (self.offhand_worn(), "offhand"),
            (self.armor[3].as_ref(), "feet"),
            (self.armor[2].as_ref(), "legs"),
            (self.armor[1].as_ref(), "chest"),
            (self.armor[0].as_ref(), "head"),
        ];
        for (stack, slot) in worn {
            let Some(stack) = stack.filter(|s| {
                mod_api::__private::item_listens(mod_api::HookId::FirstPersonOverlay, &s.item)
            }) else {
                continue;
            };
            let Ok(api_stack) = stack.try_into_api() else {
                continue;
            };
            let mut draw = crate::game::host::draw::GameDrawContext::new(self, batch);
            self.native_first_person_overlay(mod_api::__private::FirstPersonOverlayCall {
                draw: &mut draw,
                stack: &api_stack,
                slot,
            });
        }
    }
}
