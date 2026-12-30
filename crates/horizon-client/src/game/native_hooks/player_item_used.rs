use super::*;

impl Game<'_> {
    /// A server player's use of an item acted (`ServerPlayerGameMode.useItem`).
    pub(in crate::game) fn native_player_item_used(
        &mut self,
        call: mod_api::__private::PlayerItemUsedCall<'_>,
    ) {
        self.fire_player_item_used(call);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_guest_turn_tests::with_guests;
    use crate::game::{Game, Hand};
    use horizon_client::items::ItemStack;
    use mod_api::{Hooks, ModEntry, PlayerItemUsedEvent, ServerHost};
    use std::sync::{Arc, Mutex};

    type Heard = Arc<Mutex<Vec<(u128, mod_api::Hand, u32)>>>;
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_item_used(&self, _: &mut dyn ServerHost, event: &mut PlayerItemUsedEvent<'_>) {
            let heard = (event.player, event.hand, event.stack.count());
            self.0.lock().unwrap().push(heard);
        }
    }

    /// A use that acts is told with the stack as it was; one that passes is not.
    #[test]
    #[ignore = "daily"]
    fn a_mod_hears_an_item_use_that_acted() {
        let heard = Heard::default();
        let mods = vec![ModEntry::new("listen", Box::new(Listen(heard.clone())))];
        mod_platform::testing::with_mods(mods.into(), || {
            with_guests(|game: &mut Game<'_>| {
                game.world
                    .chunks
                    .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
                let mut used = |item: &str, count| {
                    let hub = &mut game.lan.as_mut().unwrap().hub;
                    hub.update_guest(12, |guest| {
                        guest.inventory[0] = Some(ItemStack::new(item, count as _));
                    })
                    .unwrap();
                    game.guest_use_item(12, 0, Hand::Main, None).unwrap();
                    std::mem::take(&mut *heard.lock().unwrap())
                };
                assert_eq!(used("minecraft:stick", 2), []);
                // Worn, thrown and drawn.
                for (item, count) in [
                    ("minecraft:iron_helmet", 1),
                    ("minecraft:snowball", 3),
                    ("minecraft:shield", 1),
                ] {
                    assert_eq!(
                        used(item, count),
                        [(12, mod_api::Hand::Main, count)],
                        "{item}"
                    );
                }
            });
        });
    }
}
