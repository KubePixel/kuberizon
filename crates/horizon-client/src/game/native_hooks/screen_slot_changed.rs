use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// `AbstractContainerMenu.triggerSlotListeners` for each slot of the client's open menu.
    pub(in crate::game) fn screen_slots_changed(&mut self) {
        if !mod_api::__private::listened(mod_api::HookId::ScreenSlotChanged) {
            return;
        }
        let Some(menu) = self.local_client_menu() else {
            return;
        };
        for slot in 0..self.menu_slot_count(menu).unwrap_or(0) {
            let new = self.menu_slot(menu, slot).flatten();
            let Some(told) = self.remote.as_mut().map(|r| r.menu.told(slot)) else {
                return;
            };
            if *told == new {
                continue;
            }
            let old = std::mem::replace(told, new.clone());
            let (Ok(old), Ok(new)) = (old.try_into_api(), new.try_into_api()) else {
                continue;
            };
            self.native_screen_slot_changed(mod_api::__private::ScreenSlotChangedCall {
                menu,
                slot,
                old: old.as_ref(),
                new: new.as_ref(),
            });
        }
    }
    /// A slot of the client's open menu holds another stack.
    pub(in crate::game) fn native_screen_slot_changed(
        &mut self,
        call: mod_api::__private::ScreenSlotChangedCall<'_>,
    ) {
        self.fire_screen_slot_changed(call);
    }
}
