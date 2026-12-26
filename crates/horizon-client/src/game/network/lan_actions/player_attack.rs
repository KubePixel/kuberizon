//! `Player.attack` asked for by a server mod: any player, a chosen entity, a chosen hand.
use super::*;
use mod_api::{EntityRef, PlayerRef};

impl Game<'_> {
    /// `ServerGamePacketListenerImpl.handleAttack` and `Player.attack` for `player` on `target`,
    /// with the stack in `hand` as the weapon, finished when it returns.
    ///
    /// The blow runs as an attack packet's does, between turns: a player victim, their thorns and
    /// the sweep take turns of their own, which the attacker's open turn would refuse. So a mod
    /// that asks during that turn (a payload handler, a hook) has it closed for the blow and
    /// opened again.
    pub(in crate::game) fn player_attack(
        &mut self,
        player: PlayerRef,
        target: EntityRef,
        hand: Hand,
    ) -> Result<bool, ActionRefused> {
        let conn = match self
            .player_handle_read(player)
            .ok_or(ActionRefused::Stale)?
        {
            crate::game::native_server::PlayerRead::Guest(guest) => guest.conn,
            crate::game::native_server::PlayerRead::Acting { .. } => {
                self.lan_acting.ok_or(ActionRefused::Stale)?
            }
        };
        let target_id = target.id() as i32;
        if target.id() == player.entity().id()
            || self
                .native_entity_target(target)
                .is_none_or(|target| self.never_attacked(target))
        {
            return Err(ActionRefused::InvalidTarget);
        }
        let own_turn = match self.lan_guest_swaps[..] {
            [] => false,
            [open] if open == conn && self.guest_turns.len() == 1 => true,
            _ => return Err(ActionRefused::Busy),
        };
        // The turn's messages stay its own; the blow's go to the player as a packet's do.
        let capture = self.chat_capture.take();
        let outer_dimension = own_turn.then(|| {
            let (swap, outer_dimension) = self.guest_turns.pop().expect("one open turn");
            self.leave_guest(swap);
            outer_dimension
        });
        let running = std::mem::replace(&mut self.player_attack_running, true);
        let struck = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.attack_between_turns(conn, target_id, hand)
        }));
        self.player_attack_running = running;
        if let Some(outer_dimension) = outer_dimension {
            let swap = self
                .guest_index(conn)
                .and_then(|gi| self.enter_guest_at(gi, conn, outer_dimension).ok())
                .expect("nobody leaves the list while a turn is set aside");
            self.guest_turns.push((swap, outer_dimension));
        }
        self.chat_capture = capture;
        struck.unwrap_or_else(|payload| std::panic::resume_unwind(payload))
    }

    /// `guest_attack` with the off-hand stack in the main hand's slot for `Hand::Off`.
    fn attack_between_turns(
        &mut self,
        conn: u32,
        target: i32,
        hand: Hand,
    ) -> Result<bool, ActionRefused> {
        let gi = self.guest_index(conn).ok_or(ActionRefused::Stale)?;
        let guest = &self.lan.as_ref().ok_or(ActionRefused::Stale)?.hub.guests[gi];
        if guest.dead || guest.dimension != self.dim.id() {
            return Err(ActionRefused::Stale);
        }
        if hand == Hand::Main {
            return self.guest_attack(conn, gi, target);
        }
        let slot = guest.selected;
        let ticked = self.exchange_hands(conn, slot, None);
        let struck = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.guest_attack(conn, gi, target)
        }));
        self.exchange_hands(conn, slot, Some(ticked));
        struck.unwrap_or_else(|payload| std::panic::resume_unwind(payload))
    }

    /// Exchanges the stacks of hotbar slot `slot` and the off hand, as they are now, and has the
    /// player's next turn put the modifiers of what each hand holds. `ticked` is the main-hand
    /// item of their last tick (`Game::attack_item`), the new stack's for none; answers the one
    /// before. Nobody is told: it lasts for one blow.
    fn exchange_hands(
        &mut self,
        conn: u32,
        slot: usize,
        ticked: Option<Option<std::sync::Arc<str>>>,
    ) -> Option<std::sync::Arc<str>> {
        let host = self.lan.as_mut()?;
        let held = host
            .hub
            .update_guest(conn, |guest| {
                std::mem::swap(&mut guest.inventory[slot], &mut guest.offhand);
                crate::game::held_items::held_attack_item(&guest.inventory, slot).cloned()
            })
            .flatten();
        let play = host.play.entry(conn).or_default();
        play.equipped = None;
        std::mem::replace(&mut play.attack_item, ticked.unwrap_or(held))
    }
}

#[cfg(test)]
#[path = "tests/player_attack_tests.rs"]
mod player_attack_tests;
