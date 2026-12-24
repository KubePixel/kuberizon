use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// One turn of `Minecraft.startUseItem` for `hand`: whether it ends the click. The mods are
    /// told of it when its result consumes the action.
    pub(in crate::game) fn use_turn(
        &mut self,
        hand: Hand,
        turn: impl FnOnce(&mut Self) -> bool,
    ) -> bool {
        let swings = self.swings_started;
        self.use_failed = false;
        let done = turn(self);
        if !std::mem::take(&mut self.use_failed) && done {
            let result = if self.swings_started == swings {
                mod_api::InteractionResult::Consume
            } else {
                mod_api::InteractionResult::Success
            };
            self.native_client_item_used(mod_api::__private::ClientItemUsedCall { hand, result });
        }
        done
    }
    /// A use click of this client's player acted.
    pub(in crate::game) fn native_client_item_used(
        &mut self,
        call: mod_api::__private::ClientItemUsedCall,
    ) {
        self.fire_client_item_used(call);
    }
}
