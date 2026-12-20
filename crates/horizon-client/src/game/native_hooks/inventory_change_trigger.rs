use super::*;

impl Game<'_> {
    /// `InventoryChangeTrigger.trigger` for one changed slot (`check_inventory_trigger`).
    pub(in crate::game) fn native_inventory_change_trigger(
        &mut self,
        player: u128,
        slot: i32,
        stack: Option<&ItemStack>,
        previous_count: u32,
        cancel: &mut bool,
    ) {
        self.fire_inventory_change_trigger(player, slot, stack, previous_count, cancel);
    }
}
