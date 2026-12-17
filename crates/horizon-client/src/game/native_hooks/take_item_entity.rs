use super::*;

impl Game<'_> {
    /// Tells the mods the client saw `entity` taken by `collector` (`amount` of it).
    pub(in crate::game) fn native_take_item_entity(
        &self,
        call: mod_api::__private::TakeItemEntityCall<'_>,
    ) {
        self.fire_take_item_entity(call);
    }
}
