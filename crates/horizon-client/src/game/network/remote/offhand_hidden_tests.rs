//! `player_offhand_hidden`: an axe in the main hand hides the off hand; a stick does not.
use super::*;

struct TwoHanded;
#[mod_api::__subscriptions]
impl Hooks for TwoHanded {
    fn player_offhand_hidden(
        &self,
        _: &dyn mod_api::Host,
        event: &mut mod_api::PlayerOffhandHiddenEvent<'_>,
    ) {
        event.hidden |= event
            .main
            .is_some_and(|s| mod_api::__private::item_key_id(s.item()) == Some("minecraft:iron_axe"));
    }
}

fn with_axe_mod(client: bool, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("axe", Box::new(TwoHanded))].into();
    mod_platform::testing::with_mods(mods, || with_interaction_game(client, test));
}

fn hold(game: &mut Game<'_>, main: &str) {
    game.inventory[game.selected] = Some(ItemStack::new(main, 1));
}

/// The off-hand shield is used beside a stick, not beside an axe; an axe taken while it is up
/// ends its use, and it is drawn and read only beside the stick. The slot keeps it throughout.
#[test]
#[ignore = "daily"]
fn a_hidden_shield_is_not_used_drawn_or_read() {
    for client in [false, true] {
        with_axe_mod(client, |game| {
            if let Some(remote) = game.remote.as_mut() {
                (remote.logged_in, remote.entity_id) = (true, 7);
            }
            game.offhand = Some(ItemStack::new("minecraft:shield", 1));
            for (main, up) in [("minecraft:stick", true), ("minecraft:iron_axe", false)] {
                hold(game, main);
                game.using = None;
                if client {
                    game.remote_use_hands(mod_api::InteractionAttempt::Press);
                } else {
                    game.guest_use = Some(super::super::super::GuestUse::Item(Hand::Off));
                    game.use_item_as_player().unwrap();
                    game.guest_use = None;
                }
                assert_eq!(game.using.is_some(), up, "client={client}, {main}");
                assert_eq!(game.offhand_worn().is_some(), up);
                let id = game.own_entity_id() as u32;
                let worn = game
                    .entity(id)
                    .and_then(|entity| game.living(entity))
                    .and_then(|living| {
                        game.living_equipment(living, mod_api::EquipmentSlot::OffHand)
                    });
                assert_eq!(worn.is_some(), up, "client={client}, {main}");
                assert!(game.offhand.is_some());
            }
            hold(game, "minecraft:iron_axe");
            game.using = Some((super::super::super::shield::OFFHAND_SLOT, 6));
            if client {
                game.remote_tick_using();
            } else {
                game.tick_using();
            }
            assert!(game.using.is_none(), "client={client}");
        });
    }
}

/// On the server a hidden totem protects nobody and its modifiers do not count, from the
/// player's next turn on, whichever way the main hand changed; the others see an empty hand.
#[test]
#[ignore = "daily"]
fn a_hidden_totem_gives_neither_modifiers_nor_a_second_life() {
    with_axe_mod(false, |game| {
        let mut totem = ItemStack::new("minecraft:totem_of_undying", 1);
        let row = Tag::compound([
            ("type", Tag::String("minecraft:armor".into())),
            ("id", Tag::String("test:totem".into())),
            ("amount", Tag::Double(5f64.to_bits())),
            ("operation", Tag::String("add_value".into())),
            ("slot", Tag::String("offhand".into())),
        ]);
        totem
            .data_mut()
            .set_other("minecraft:attribute_modifiers", Some(Tag::List(vec![row])));
        game.offhand = Some(totem);
        for (main, armor) in [
            ("minecraft:stick", 5.0),
            ("minecraft:iron_axe", 0.0),
            ("minecraft:stick", 5.0),
        ] {
            hold(game, main);
            game.apply_equipment();
            game.update_totem_ready();
            let player = game.player.as_mut().unwrap();
            assert_eq!(
                player.attribute("minecraft:armor").unwrap(),
                armor,
                "{main}"
            );
            assert_eq!(player.health.totem_ready, armor > 0.0, "{main}");
        }
    });
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("axe", Box::new(TwoHanded))].into();
    mod_platform::testing::with_mods(mods, || {
        super::super::super::native_guest_turn_tests::with_guests(|game| {
            for (main, hidden) in [("minecraft:iron_axe", true), ("minecraft:stick", false)] {
                let hub = &mut game.lan.as_mut().unwrap().hub;
                hub.update_guest(12, |guest| {
                    guest.inventory[guest.selected] = Some(ItemStack::new(main, 1));
                    guest.offhand = Some(ItemStack::new("minecraft:shield", 1));
                })
                .unwrap();
                game.note_hidden_offhands();
                let guest = game.lan.as_ref().unwrap().hub.guest(12).unwrap();
                assert_eq!(guest.offhand_hidden, hidden, "{main}");
            }
        });
    });
}
