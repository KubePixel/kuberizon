use super::*;

impl Game<'_> {
    /// `LivingEntity.getItemBySlot(OFFHAND)` of the player in place: the off hand as equipment,
    /// none while a mod hides it. The slot itself is `Game::offhand`.
    pub(in crate::game) fn offhand_worn(&self) -> Option<&ItemStack> {
        self.offhand.as_ref().filter(|_| !self.offhand_hidden())
    }

    /// Whether a mod hides the off hand of the player in place.
    pub(in crate::game) fn offhand_hidden(&self) -> bool {
        self.hides_offhand(
            self.own_entity_id(),
            self.stack_in(self.selected),
            self.offhand.as_ref(),
        )
    }

    /// `offhand_hidden` for a server player between turns.
    pub(in crate::game) fn guest_offhand_hidden(
        &self,
        guest: &horizon_client::lan::guest::Guest,
    ) -> bool {
        self.hides_offhand(
            guest.entity_id,
            guest.inventory.get(guest.selected).and_then(Option::as_ref),
            guest.offhand.as_ref(),
        )
    }

    fn hides_offhand(
        &self,
        player: i32,
        main: Option<&ItemStack>,
        off: Option<&ItemStack>,
    ) -> bool {
        let Some(off) = off else {
            return false;
        };
        if !mod_api::__private::listened(mod_api::HookId::PlayerOffhandHidden) {
            return false;
        }
        // A listener that reads the off hand is not asked about its own read.
        if self.asking_offhand.replace(true) {
            return false;
        }
        let mut hidden = false;
        if let (Ok(main), Ok(off)) = (
            main.map(|stack| stack.try_into_api()).transpose(),
            off.try_into_api(),
        ) {
            self.native_player_offhand_hidden(mod_api::__private::PlayerOffhandHiddenCall {
                player: player as u32,
                main: main.as_ref(),
                offhand: &off,
                hidden: &mut hidden,
            });
        }
        self.asking_offhand.set(false);
        hidden
    }

    #[inline(never)]
    fn native_player_offhand_hidden(&self, call: mod_api::__private::PlayerOffhandHiddenCall<'_>) {
        self.fire_player_offhand_hidden(call);
    }

    /// Notes for the tracker, which sends each player's equipment to the others, whose off hand is
    /// hidden this tick.
    pub(in crate::game) fn note_hidden_offhands(&mut self) {
        let count = self.lan.as_ref().map_or(0, |host| host.hub.guests.len());
        for gi in 0..count {
            let Some(host) = self.lan.as_ref() else {
                return;
            };
            let guest = &host.hub.guests[gi];
            let hidden = self.guest_offhand_hidden(guest);
            if guest.offhand_hidden != hidden
                && let Some(host) = self.lan.as_mut()
            {
                host.hub
                    .guests
                    .update(gi, |guest| guest.offhand_hidden = hidden);
            }
        }
    }
}
