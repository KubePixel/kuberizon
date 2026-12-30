#![cfg(test)]
//! Behaviour tests for the player, menu and command hooks of
//! `docs/design/mod-api/test-packages/players-and-menus.md`: a test mod listens, the engine
//! runs the real path (a guest's packet, a command, a tick), and the assertions are on what the
//! engine did with the answer.
use crate::game::{Game, native_guest_turn_tests::with_guests};
use horizon_protocol::packets::play::{self, Serverbound as S};
use mod_api::{Hooks, ModEntry, ServerHost};
use std::sync::{Arc, Mutex};

/// Runs `test` in a serving game with a LAN host and guests 12 and 13 (UUID = connection),
/// the mod `listener` installed.
fn with_listener(listener: impl Hooks + 'static, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![ModEntry::new("coverage", Box::new(listener))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_guests(test);
    });
}

fn open_chest_menu(game: &mut Game<'_>, uuid: u128, rows: u8) -> i32 {
    let host: &mut dyn ServerHost = game;
    host.open_menu(
        uuid,
        rows,
        mod_api::Text::literal("coverage"),
        Vec::new(),
        mod_api::MenuReplace::CloseFirst,
    )
    .unwrap()
    .unwrap()
}

fn guest_menu_window(game: &Game<'_>, conn: u32) -> Option<i32> {
    let host = game.lan.as_ref()?;
    host.hub
        .guests
        .iter()
        .find(|g| g.conn == conn)?
        .menu
        .as_ref()
        .map(|m| m.window)
}

type Heard = Arc<Mutex<Vec<String>>>;

/// `menu_closed`: a guest closing the menu a mod opened tells the mod, once, which window, and
/// the guest holds no menu afterwards; a second menu opened over the first tells the first's
/// close as well.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_close_of_the_menu_it_opened_for_a_guest() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn menu_closed(&self, _: &mut dyn ServerHost, event: &mut mod_api::MenuClosedEvent) {
            self.0
                .lock()
                .unwrap()
                .push(format!("closed {} {}", event.uuid, event.window));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        let first = open_chest_menu(game, 12, 1);
        assert_eq!(guest_menu_window(game, 12), Some(first));
        game.run_native_menu_events();
        assert!(heard.lock().unwrap().is_empty(), "opening is not a close");
        game.lan_guest_packet(
            12,
            S::ContainerClose(play::ContainerClose { container: first }),
        );
        game.run_native_menu_events();
        assert_eq!(guest_menu_window(game, 12), None);
        assert_eq!(*heard.lock().unwrap(), [format!("closed 12 {first}")]);
        // A menu opened over another closes the old one for the mods.
        let second = open_chest_menu(game, 12, 2);
        let third = open_chest_menu(game, 12, 3);
        game.run_native_menu_events();
        assert_ne!(second, third);
        assert_eq!(
            *heard.lock().unwrap(),
            [format!("closed 12 {first}"), format!("closed 12 {second}")]
        );
        // The other guest's menu is not told.
        game.lan_guest_packet(
            12,
            S::ContainerClose(play::ContainerClose { container: third }),
        );
        game.run_native_menu_events();
        assert_eq!(heard.lock().unwrap().len(), 3);
        assert_eq!(heard.lock().unwrap()[2], format!("closed 12 {third}"));
    });
}

/// `menu_clicked`: a guest's click in a mod's menu reaches the mod with the slot, button and mode
/// the packet carried, and moves nothing: the guest's inventory and cursor are as they were.
#[test]
#[ignore = "daily"]
fn a_click_in_a_mod_menu_reaches_the_mod_and_moves_nothing() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn menu_clicked(&self, _: &mut dyn ServerHost, event: &mut mod_api::MenuClickedEvent) {
            self.0.lock().unwrap().push(format!(
                "click {} {} slot {} button {} mode {}",
                event.uuid, event.window, event.slot, event.button, event.mode
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        let stone = horizon_client::items::ItemStack::new("minecraft:stone", 5);
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| g.inventory[0] = Some(stone.clone()))
            .unwrap();
        let window = open_chest_menu(game, 12, 1);
        game.lan_guest_packet(
            12,
            S::ContainerClick(play::ContainerClick {
                container: window,
                state: 0,
                slot: 3,
                button: 1,
                input: 0,
                changed: Vec::new(),
                carried: None,
            }),
        );
        game.run_native_menu_events();
        assert_eq!(
            *heard.lock().unwrap(),
            [format!("click 12 {window} slot 3 button 1 mode 0")]
        );
        let hub = &game.lan.as_ref().unwrap().hub;
        let guest = hub.guests.iter().find(|g| g.conn == 12).unwrap();
        assert_eq!(guest.inventory[0], Some(stone));
        assert_eq!(guest.carried, None);
        // A click in the guest's own inventory (window 0) is vanilla's, not the mod's.
        game.lan_guest_packet(
            12,
            S::ContainerClick(play::ContainerClick {
                container: 0,
                state: 0,
                slot: 9,
                button: 0,
                input: 0,
                changed: Vec::new(),
                carried: None,
            }),
        );
        game.run_native_menu_events();
        assert_eq!(heard.lock().unwrap().len(), 1);
    });
}

type Stack = Option<horizon_client::items::ItemStack>;

/// The guest's off hand and selected hotbar stack.
fn hands_of(game: &Game<'_>, conn: u32) -> (Stack, Stack) {
    let hub = &game.lan.as_ref().unwrap().hub;
    let g = hub.guests.iter().find(|g| g.conn == conn).unwrap();
    (g.offhand.clone(), g.inventory[g.selected].clone())
}

/// `player_sprint`: START and STOP_SPRINTING packets tell the mod which one, for which guest.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_guest_start_and_stop_sprinting() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_sprint(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerSprintEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.player, event.name, event.sprinting
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        for action in [1, 2, 0] {
            game.lan_guest_packet(
                12,
                S::PlayerCommand(play::PlayerCommand {
                    id: 31,
                    action,
                    data: 0,
                }),
            );
        }
        assert_eq!(
            *heard.lock().unwrap(),
            ["12 guest12 true", "12 guest12 false"]
        );
    });
}

/// `player_arm_swing` and `player_attack_cooldown_reset`: a punch resets the cooldown, then
/// swings the main hand, once each.
#[test]
#[ignore = "daily"]
fn a_punch_tells_the_mods_the_swing_and_the_cooldown_reset() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_arm_swing(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerArmSwingEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("swing {} {}", event.name, event.hand));
        }
        fn player_attack_cooldown_reset(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerAttackCooldownResetEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!("reset {}", event.name));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.lan_guest_packet(12, S::Punch(Default::default()));
        assert_eq!(
            *heard.lock().unwrap(),
            ["reset guest12", "swing guest12 mainhand"]
        );
    });
}

/// `player_swap_with_equipment_slot`: the swap-hands action swaps the guest's hands, then tells
/// the mod "offhand".
#[test]
#[ignore = "daily"]
fn swapping_hands_swaps_the_stacks_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_swap_with_equipment_slot(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerSwapWithEquipmentSlotEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.slot));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        let stone = horizon_client::items::ItemStack::new("minecraft:stone", 2);
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                let slot = g.selected;
                g.inventory[slot] = Some(stone.clone());
                g.offhand = None;
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::PlayerAction(play::PlayerAction {
                action: 7,
                pos: [0; 3],
                direction: 0,
                sequence: 0,
            }),
        );
        let (offhand, main) = hands_of(game, 12);
        assert_eq!(offhand, Some(stone));
        assert_eq!(main, None);
        assert_eq!(*heard.lock().unwrap(), ["guest12 offhand"]);
    });
}

fn guest_slot(game: &Game<'_>, conn: u32, slot: usize) -> Stack {
    let hub = &game.lan.as_ref().unwrap().hub;
    hub.guests
        .iter()
        .find(|g| g.conn == conn)
        .unwrap()
        .menu_slot(slot)
}

fn wire_stack(
    game: &mut Game<'_>,
    item: &str,
    count: i32,
) -> Option<horizon_protocol::item::Stack> {
    let id = game.lan.as_mut().unwrap().hub.item_id(&Arc::from(item));
    Some(horizon_protocol::item::Stack::new(id, count))
}

/// `creative_slot`: a creative guest's slot write is heard before it happens; a mod's cancel keeps
/// the slot as it was, and without a cancel the slot takes the stack.
#[test]
#[ignore = "daily"]
fn a_part_cancels_a_creative_slot_write() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn creative_slot(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::CreativeSlotEvent<'_>,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!(
                "{} {} {} {}",
                event.name, event.slot, event.item, event.count
            ));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| g.change_game_mode(1))
            .unwrap();
        let packet = |game: &mut Game<'_>, slot| {
            let item = wire_stack(game, "minecraft:stone", 3);
            game.lan_guest_packet(
                12,
                S::SetCreativeModeSlot(play::SetCreativeModeSlot { slot, item }),
            );
        };
        packet(game, 36);
        assert_eq!(
            guest_slot(game, 12, 36),
            None,
            "a cancelled write changes nothing"
        );
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        packet(game, 37);
        assert_eq!(
            guest_slot(game, 12, 37),
            Some(horizon_client::items::ItemStack::new("minecraft:stone", 3))
        );
        assert_eq!(
            *heard.lock().unwrap(),
            [
                "guest12 36 minecraft:stone 3",
                "guest12 37 minecraft:stone 3"
            ]
        );
    });
}

/// `player_bundle_item_select`: a guest's selection in a bundle in their hotbar selects the item
/// (`bundle_selected`), and the mod hears the slot and index.
#[test]
#[ignore = "daily"]
fn a_bundle_selection_selects_the_item_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_bundle_item_select(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerBundleItemSelectEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {} {}", event.name, event.slot, event.index));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        let mut bundle = horizon_client::items::ItemStack::new("minecraft:bundle", 1);
        bundle
            .extra
            .get_or_insert_with(Default::default)
            .bundle_contents = vec![
            horizon_client::items::ItemStack::new("minecraft:stone", 2),
            horizon_client::items::ItemStack::new("minecraft:dirt", 2),
        ];
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| g.inventory[0] = Some(bundle.clone()))
            .unwrap();
        game.lan_guest_packet(
            12,
            S::SelectBundleItem(play::SelectBundleItem { slot: 36, index: 1 }),
        );
        let hub = &game.lan.as_ref().unwrap().hub;
        let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
        assert_eq!(
            g.inventory[0]
                .as_ref()
                .unwrap()
                .extra
                .as_ref()
                .unwrap()
                .bundle_selected
                .0,
            1
        );
        assert_eq!(*heard.lock().unwrap(), ["guest12 36 1"]);
    });
}

/// `player_pong`: the game tells the mods which guest answered which ping.
#[test]
#[ignore = "daily"]
fn a_mod_hears_which_guest_answered_which_ping() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_pong(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerPongEvent<'_>) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {} {}", event.player, event.name, event.id));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.announce_player_pong(13, 7);
        game.announce_player_pong(99, 8);
        assert_eq!(
            *heard.lock().unwrap(),
            ["13 guest13 7"],
            "a connection with no guest is not told"
        );
    });
}

/// `player_edit_book`: a guest's edit of the book and quill in their hand is heard first; a mod's
/// cancel leaves the book as it was, and without one the pages are written.
#[test]
#[ignore = "daily"]
fn a_part_cancels_a_book_edit() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_edit_book(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerEditBookEvent<'_>,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {} {}", event.name, event.pages, event.signing));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:writable_book",
                    1,
                ));
            })
            .unwrap();
        let edit = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::EditBook(play::EditBook {
                    slot: 0,
                    pages: vec!["hello".into()],
                    title: None,
                }),
            );
        };
        let pages = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
            g.inventory[0]
                .as_ref()
                .unwrap()
                .extra
                .as_ref()
                .map(|e| e.writable_pages.clone())
                .unwrap_or_default()
        };
        edit(game);
        assert!(pages(game).is_empty(), "a cancelled edit writes nothing");
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        edit(game);
        assert_eq!(pages(game), ["hello"]);
        assert_eq!(
            *heard.lock().unwrap(),
            ["guest12 1 false", "guest12 1 false"]
        );
    });
}

/// `player_launch_projectile` and `player_egg_throw`: a guest throwing an egg launches one
/// projectile, uses up one egg, and the mods hear the launch and the egg throw; a snowball is
/// a launch but no egg throw.
#[test]
#[ignore = "daily"]
fn throwing_an_egg_launches_a_projectile_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_launch_projectile(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerLaunchProjectileEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("launch {}", event.item));
        }
        fn player_egg_throw(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerEggThrowEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!("egg {}", event.name));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        for item in ["minecraft:egg", "minecraft:snowball"] {
            game.lan
                .as_mut()
                .unwrap()
                .hub
                .update_guest(12, |g| {
                    g.inventory[0] = Some(horizon_client::items::ItemStack::new(item, 4))
                })
                .unwrap();
            let before = game.creatures.projectiles.len();
            game.lan_guest_packet(
                12,
                S::UseItem(play::UseItem {
                    hand: 0,
                    sequence: 1,
                    yaw: 0.0,
                    pitch: 0.0,
                }),
            );
            assert_eq!(game.creatures.projectiles.len(), before + 1, "{item}");
            let hub = &game.lan.as_ref().unwrap().hub;
            let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
            assert_eq!(g.inventory[0].as_ref().unwrap().count, 3, "{item}");
        }
        assert_eq!(
            *heard.lock().unwrap(),
            [
                "egg guest12",
                "launch minecraft:egg",
                "launch minecraft:snowball"
            ]
        );
    });
}

fn interact(game: &mut Game<'_>, id: i32) {
    game.lan_guest_packet(
        12,
        S::Interact(play::Interact {
            id,
            hand: 0,
            location: [0.0; 3],
            secondary: false,
        }),
    );
}

/// `player_item_frame_change`: a guest putting an item in a frame fills it and uses up the item;
/// a second use rotates it; the mod hears each, with the frame's state after.
#[test]
#[ignore = "daily"]
fn an_item_frame_use_changes_the_frame_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_item_frame_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerItemFrameChangeEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.action, event.item, event.rotation
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.item_frames.push(horizon_client::entities::ItemFrame {
            attachment_lifetime: Default::default(),
            join: Default::default(),
            id: 951,
            pos: [3, 64, 6],
            facing: 3,
            glow: false,
            item: None,
            rotation: 0,
            drop_chance: 1.0,
            fixed: false,
            invisible: false,
            check_interval: 0,
            custom_name: None,
            random: horizon_core::random::EntityRandom::own(
                horizon_core::random::LegacyRandom::new(1),
            ),
        });
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:stone", 2))
            })
            .unwrap();
        interact(game, 951);
        assert_eq!(
            game.item_frames[0]
                .item
                .as_ref()
                .map(|s| s.item.to_string()),
            Some("minecraft:stone".into())
        );
        assert_eq!(hands_of(game, 12).1.map(|s| s.count), Some(1));
        interact(game, 951);
        assert_eq!(game.item_frames[0].rotation, 1);
        assert_eq!(
            *heard.lock().unwrap(),
            ["put minecraft:stone 0", "rotate minecraft:stone 1"]
        );
    });
}

/// `player_xp_level_change` and `player_level_change`: `/experience add` of levels to a guest is
/// asked first (the mod may change or cancel the levels), and the applied change is told after.
#[test]
#[ignore = "daily"]
fn a_part_changes_and_cancels_the_levels_a_command_gives() {
    use std::sync::atomic::{AtomicI32, Ordering};
    /// 0 keeps the levels, 1 cancels, otherwise the levels become this answer.
    struct Listen(Heard, Arc<AtomicI32>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_xp_level_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerXpLevelChangeEvent<'_>,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("asked {} {}", event.name, event.levels));
            match self.1.load(Ordering::Relaxed) {
                0 => mod_api::Flow::Continue,
                1 => mod_api::Flow::Cancel,
                n => {
                    event.levels = n;
                    mod_api::Flow::Continue
                }
            }
        }
        fn player_level_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerLevelChangeEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("changed {} {}", event.from, event.to));
        }
    }
    let heard = Heard::default();
    let answer = Arc::new(AtomicI32::new(1));
    with_listener(Listen(heard.clone(), answer.clone()), |game| {
        game.set_allow_commands(true);
        let level = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            hub.guests.iter().find(|g| g.conn == 12).unwrap().xp_level
        };
        assert!(game.run_command("experience add guest12 5 levels"));
        assert_eq!(level(game), 0, "a cancelled change leaves the level");
        answer.store(10, Ordering::Relaxed);
        assert!(game.run_command("experience add guest12 5 levels"));
        assert_eq!(level(game), 10, "the mod's levels are the ones given");
        answer.store(0, Ordering::Relaxed);
        assert!(game.run_command("experience add guest12 2 levels"));
        assert_eq!(level(game), 12);
        assert_eq!(
            *heard.lock().unwrap(),
            [
                "asked guest12 5",
                "asked guest12 5",
                "changed 0 10",
                "asked guest12 2",
                "changed 10 12"
            ]
        );
    });
}

fn guest_position(game: &Game<'_>, conn: u32) -> [f64; 3] {
    let hub = &game.lan.as_ref().unwrap().hub;
    hub.guests.iter().find(|g| g.conn == conn).unwrap().position
}

/// `player_teleported`: `/tp` of a guest moves them and tells the mods where from and to.
#[test]
#[ignore = "daily"]
fn a_command_teleport_moves_the_guest_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_teleported(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerTeleportedEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {:?} {:?} {}",
                event.name, event.from, event.to, event.dimension
            ));
        }
        fn player_teleport_cause(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerTeleportCauseEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("cause {} {}", event.name, event.cause));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.set_allow_commands(true);
        assert!(game.run_command("tp guest12 10 70 12"));
        assert_eq!(guest_position(game, 12), [10.5, 70.0, 12.5]);
        let heard = heard.lock().unwrap();
        assert!(heard.contains(
            &"guest12 [3.0, 64.0, 5.0] [10.5, 70.0, 12.5] minecraft:overworld".to_owned()
        ));
        assert!(heard.contains(&"cause guest12 command".to_owned()));
    });
}

/// `player_xp_change`: `/experience add ... points` is asked first; the mod may change the points
/// or cancel.
#[test]
#[ignore = "daily"]
fn a_part_changes_and_cancels_the_points_a_command_gives() {
    use std::sync::atomic::{AtomicI32, Ordering};
    /// 0 keeps the points, 1 cancels, otherwise the points become this answer.
    struct Listen(Heard, Arc<AtomicI32>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_xp_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerXpChangeEvent<'_>,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.amount));
            match self.1.load(Ordering::Relaxed) {
                0 => mod_api::Flow::Continue,
                1 => mod_api::Flow::Cancel,
                n => {
                    event.amount = n;
                    mod_api::Flow::Continue
                }
            }
        }
    }
    let heard = Heard::default();
    let answer = Arc::new(AtomicI32::new(1));
    with_listener(Listen(heard.clone(), answer.clone()), |game| {
        game.set_allow_commands(true);
        let total = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            hub.guests.iter().find(|g| g.conn == 12).unwrap().xp_total
        };
        assert!(game.run_command("experience add guest12 5 points"));
        assert_eq!(total(game), 0, "a cancelled change gives nothing");
        answer.store(9, Ordering::Relaxed);
        assert!(game.run_command("experience add guest12 5 points"));
        assert_eq!(total(game), 9);
        answer.store(0, Ordering::Relaxed);
        assert!(game.run_command("experience add guest12 2 points"));
        assert_eq!(total(game), 11);
        assert_eq!(heard.lock().unwrap().len(), 3);
    });
}

/// `player_recipe_discovered`: `/recipe give` is asked per recipe; a mod's cancel keeps the recipe
/// locked.
#[test]
#[ignore = "daily"]
fn a_part_cancels_a_recipe_unlock() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_recipe_discovered(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerRecipeDiscoveredEvent<'_>,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.recipe));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.set_allow_commands(true);
        let knows = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            hub.guests
                .iter()
                .find(|g| g.conn == 12)
                .unwrap()
                .recipe_book
                .knows("minecraft:stick")
        };
        game.run_command("recipe give guest12 minecraft:stick");
        assert!(!knows(game), "a cancelled unlock keeps the recipe locked");
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        game.run_command("recipe give guest12 minecraft:stick");
        assert!(knows(game));
        assert_eq!(heard.lock().unwrap()[0], "guest12 minecraft:stick");
    });
}

/// `player_flower_pot_manipulate`: a guest using a poppy on an empty pot pots it, uses up the
/// flower, and the mods hear where and what.
#[test]
#[ignore = "daily"]
fn potting_a_flower_changes_the_block_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_flower_pot_manipulate(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerFlowerPotManipulateEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {:?} {}", event.name, event.pos, event.plant));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let pot = registry.default_state("minecraft:flower_pot").unwrap();
        let potted = registry.default_state("minecraft:potted_poppy").unwrap();
        game.world.set(3, 63, 6, pot).unwrap();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:poppy", 2))
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [3, 63, 6],
                face: 1,
                cursor: [0.5, 0.5, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        assert_eq!(game.world.block(3, 63, 6), potted);
        assert_eq!(hands_of(game, 12).1.map(|s| s.count), Some(1));
        assert_eq!(
            *heard.lock().unwrap(),
            ["guest12 [3, 63, 6] minecraft:poppy"]
        );
    });
}

/// `player_insert_lectern_book`: a guest using a book on a lectern puts it there (the block shows
/// a book, the hand is empty) and the mods hear where and which book.
#[test]
#[ignore = "daily"]
fn a_book_used_on_a_lectern_is_placed_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_insert_lectern_book(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerInsertLecternBookEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {:?}", event.name, event.pos));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let lectern = registry.default_state("minecraft:lectern").unwrap();
        game.world.set(3, 63, 6, lectern).unwrap();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:writable_book",
                    1,
                ))
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [3, 63, 6],
                face: 1,
                cursor: [0.5, 0.5, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        let with_book = registry
            .resolve(&horizon_world::chunk::BlockState {
                name: "minecraft:lectern".into(),
                properties: [
                    ("facing".to_string(), "north".to_string()),
                    ("has_book".to_string(), "true".to_string()),
                    ("powered".to_string(), "false".to_string()),
                ]
                .into(),
            })
            .unwrap();
        assert_eq!(game.world.block(3, 63, 6), with_book);
        assert_eq!(hands_of(game, 12).1, None);
        assert_eq!(*heard.lock().unwrap(), ["guest12 [3, 63, 6]"]);
    });
}

/// `player_name_entity`: a guest using a named name tag on a sheep names it, uses up the tag, and
/// the mods hear which entity and what name.
#[test]
#[ignore = "daily"]
fn a_name_tag_names_the_mob_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_name_entity(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerNameEntityEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.name, event.entity_id, event.entity_name
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.mobs.push(horizon_client::mobs::Mob::new(
            77,
            game.res.mob_types().get("minecraft:sheep").unwrap().clone(),
            horizon_core::geometry::Vec3::new(3.0, 64.0, 6.5),
            0.0,
        ));
        let mut tag = horizon_client::items::ItemStack::new("minecraft:name_tag", 1);
        tag.data_mut().custom_name = Some(horizon_core::nbt::Tag::String("Dolly".into()));
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| g.inventory[0] = Some(tag.clone()))
            .unwrap();
        interact(game, 77);
        assert_eq!(game.mobs[0].custom_name.as_deref(), Some("Dolly"));
        assert!(game.mobs[0].persistent);
        assert_eq!(hands_of(game, 12).1, None);
        assert_eq!(*heard.lock().unwrap(), ["guest12 77 Dolly"]);
    });
}

/// `player_toggle_entity_age_lock`: a golden dandelion on a baby sheep freezes its growth, a
/// second one lets it grow again; the mods hear the new state each time.
#[test]
#[ignore = "daily"]
fn a_golden_dandelion_toggles_a_babys_age_lock_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_toggle_entity_age_lock(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerToggleEntityAgeLockEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.name, event.entity_id, event.locked
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        let mut lamb = horizon_client::mobs::Mob::new(
            77,
            game.res.mob_types().get("minecraft:sheep").unwrap().clone(),
            horizon_core::geometry::Vec3::new(3.0, 64.0, 6.5),
            0.0,
        );
        lamb.extra.age = -24000;
        game.mobs.push(lamb);
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:golden_dandelion",
                    4,
                ));
            })
            .unwrap();
        interact(game, 77);
        assert!(game.mobs[0].extra.age_locked);
        // The lock's particle timer refuses another use at once.
        interact(game, 77);
        assert!(game.mobs[0].extra.age_locked);
        game.mobs[0].extra.age_lock_particle_timer = 0;
        interact(game, 77);
        assert!(!game.mobs[0].extra.age_locked);
        assert_eq!(
            *heard.lock().unwrap(),
            ["guest12 77 true", "guest12 77 false"]
        );
    });
}

/// `player_ready_arrow` and `player_stop_using_item`: releasing a drawn bow tells the mods the
/// arrow and the stop, once; a second release has nothing in use and tells them nothing.
#[test]
#[ignore = "daily"]
fn releasing_a_drawn_bow_tells_the_mods_once() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_ready_arrow(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerReadyArrowEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("ready {} {}", event.name, event.arrow));
        }
        fn player_stop_using_item(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerStopUsingItemEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!("stop {}", event.name));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:bow", 1));
                g.inventory[9] = Some(horizon_client::items::ItemStack::new("minecraft:arrow", 8));
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::UseItem(play::UseItem {
                hand: 0,
                sequence: 1,
                yaw: 0.0,
                pitch: 0.0,
            }),
        );
        let release = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::PlayerAction(play::PlayerAction {
                    action: 6,
                    pos: [0; 3],
                    direction: 0,
                    sequence: 0,
                }),
            );
        };
        release(game);
        release(game);
        assert_eq!(
            *heard.lock().unwrap(),
            ["ready guest12 minecraft:arrow", "stop guest12"]
        );
    });
}

/// `player_lectern_page_change` and `player_take_lectern_book`: a guest turning the page of a
/// lectern's book and then taking it; the mods hear the page and the book, and the lectern is
/// empty afterwards with the book in the guest's inventory.
#[test]
#[ignore = "daily"]
fn turning_a_lectern_page_and_taking_its_book_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_lectern_page_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerLecternPageChangeEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("page {:?} {}", event.pos, event.page));
        }
        fn player_take_lectern_book(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerTakeLecternBookEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("take {:?} {}", event.pos, event.book));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let lectern = registry.default_state("minecraft:lectern").unwrap();
        game.world.set(3, 63, 6, lectern).unwrap();
        let mut book = horizon_client::items::ItemStack::new("minecraft:writable_book", 1);
        book.data_mut().writable_pages = vec!["a".into(), "b".into(), "c".into()];
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| g.inventory[0] = Some(book.clone()))
            .unwrap();
        let use_lectern = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::UseItemOn(play::UseItemOn {
                    hand: 0,
                    pos: [3, 63, 6],
                    face: 1,
                    cursor: [0.5, 0.5, 0.5],
                    inside: false,
                    world_border: false,
                    sequence: 1,
                }),
            );
        };
        use_lectern(game);
        use_lectern(game);
        let window = crate::game::native_menus::open_menu_of(game.lan.as_ref().unwrap(), 12)
            .expect("the lectern's menu opened")
            .0;
        let button = |game: &mut Game<'_>, button| {
            game.lan_guest_packet(
                12,
                S::ContainerButtonClick(play::ContainerButtonClick {
                    container: window,
                    button,
                }),
            );
        };
        button(game, 2);
        button(game, 3);
        assert_eq!(
            game.world.block(3, 63, 6),
            lectern,
            "the book left the lectern"
        );
        let hub = &game.lan.as_ref().unwrap().hub;
        let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
        assert!(
            g.inventory
                .iter()
                .flatten()
                .any(|s| &*s.item == "minecraft:writable_book")
        );
        assert_eq!(
            *heard.lock().unwrap(),
            [
                "page [3, 63, 6] 1",
                "take [3, 63, 6] minecraft:writable_book"
            ]
        );
    });
}

/// `player_map_filled`: a guest using an empty map gets a filled one in hand, and the mods hear
/// the new map's id.
#[test]
#[ignore = "daily"]
fn using_an_empty_map_fills_it_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_map_filled(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerMapFilledEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.map_id));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:map", 1));
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::UseItem(play::UseItem {
                hand: 0,
                sequence: 1,
                yaw: 0.0,
                pitch: 0.0,
            }),
        );
        let held = hands_of(game, 12).1.expect("the filled map is in hand");
        assert_eq!(&*held.item, "minecraft:filled_map");
        let id = held.extra.as_ref().unwrap().map_id.unwrap();
        assert_eq!(*heard.lock().unwrap(), [format!("guest12 {id}")]);
    });
}

/// `explosion_prime`: a server explosion is announced with its centre and radius, and then
/// still destroys the blocks around it.
#[test]
#[ignore = "daily"]
fn an_explosion_is_announced_and_still_happens() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn explosion_prime(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::ExplosionPrimeEvent,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{:?} {}", event.center, event.radius));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let dirt = registry.default_state("minecraft:dirt").unwrap();
        game.options.dedicated = Some(Vec::new());
        game.world.set(2, 65, 3, dirt).unwrap();
        game.server_explode(
            [1.5, 65.5, 3.5],
            4.0,
            crate::game::explosion::BlockInteraction::Destroy,
            false,
        )
        .unwrap();
        assert_eq!(game.world.block(2, 65, 3), game.world.air);
        assert_eq!(*heard.lock().unwrap(), ["[1.5, 65.5, 3.5] 4"]);
    });
}

/// `player_fish`: a guest's cast is asked first; a cancelled cast puts no line in the water, so
/// the next use is a cast again, while an allowed one makes the next use a reel-in.
#[test]
#[ignore = "daily"]
fn a_part_cancels_a_fishing_cast() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_fish(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerFishEvent<'_>,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!("{}", event.state));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:fishing_rod",
                    1,
                ));
            })
            .unwrap();
        let use_rod = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::UseItem(play::UseItem {
                    hand: 0,
                    sequence: 1,
                    yaw: 0.0,
                    pitch: 0.0,
                }),
            );
        };
        use_rod(game);
        use_rod(game);
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        use_rod(game);
        use_rod(game);
        let heard = heard.lock().unwrap();
        assert_eq!(
            heard[..3],
            ["0", "0", "0"],
            "no line stays in the water while casts are cancelled"
        );
        assert_ne!(heard[3], "0", "an allowed cast leaves a line to reel in");
    });
}

/// `can_player_sleep`, `player_bed_enter` and `player_deep_sleep`: a mod's problem refuses the
/// bed, a cancelled bed entry keeps the guest standing, and an allowed one puts them to sleep, and
/// after 100 ticks the mods hear the deep sleep once.
#[test]
#[ignore = "daily"]
fn a_part_refuses_a_bed_and_hears_the_deep_sleep() {
    use std::sync::atomic::{AtomicI32, Ordering};
    /// 1 refuses with a problem, 2 cancels the bed entry, 0 leaves both alone.
    struct Listen(Heard, Arc<AtomicI32>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn can_player_sleep(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::CanPlayerSleepEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!("can {:?}", event.pos));
            if self.1.load(Ordering::Relaxed) == 1 {
                *event.problem = Some("other_problem".into());
            }
        }
        fn player_bed_enter(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerBedEnterEvent<'_>,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("enter {:?}", event.pos));
            if self.1.load(Ordering::Relaxed) == 2 {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
        fn player_deep_sleep(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerDeepSleepEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!("deep {}", event.name));
        }
    }
    let heard = Heard::default();
    let mode = Arc::new(AtomicI32::new(1));
    with_listener(Listen(heard.clone(), mode.clone()), |game| {
        game.set_allow_commands(true);
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.world.day_time = 18_000;
        let registry = game.pack.assets.registry;
        for (z, part) in [(8, "foot"), (7, "head")] {
            let state = registry
                .resolve(&horizon_world::chunk::BlockState {
                    name: "minecraft:red_bed".into(),
                    properties: [
                        ("facing".to_string(), "north".to_string()),
                        ("occupied".to_string(), "false".to_string()),
                        ("part".to_string(), part.to_string()),
                    ]
                    .into(),
                })
                .unwrap();
            game.world.set(3, 63, z, state).unwrap();
        }
        let sleeping = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            hub.guests.iter().find(|g| g.conn == 12).unwrap().sleeping
        };
        let use_bed = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::UseItemOn(play::UseItemOn {
                    hand: 0,
                    pos: [3, 63, 7],
                    face: 1,
                    cursor: [0.5, 0.5, 0.5],
                    inside: false,
                    world_border: false,
                    sequence: 1,
                }),
            );
        };
        use_bed(game);
        assert!(!sleeping(game), "a mod's problem refuses the bed");
        mode.store(2, Ordering::Relaxed);
        use_bed(game);
        assert!(
            !sleeping(game),
            "a cancelled bed entry keeps the guest standing"
        );
        mode.store(0, Ordering::Relaxed);
        use_bed(game);
        assert!(sleeping(game));
        for _ in 0..105 {
            game.tick().unwrap();
        }
        let heard = heard.lock().unwrap();
        assert_eq!(
            heard.iter().filter(|line| line.starts_with("can ")).count(),
            3
        );
        assert_eq!(
            heard
                .iter()
                .filter(|line| line.starts_with("enter "))
                .count(),
            2
        );
        assert_eq!(
            heard.iter().filter(|line| *line == "deep guest12").count(),
            1
        );
    });
}

/// `player_advancement_done`: granting a guest an advancement tells the mods once; granting it
/// again, already done, tells them nothing.
#[test]
#[ignore = "daily"]
fn a_mod_hears_an_advancement_completed_once() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_advancement_done(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerAdvancementDoneEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.advancement));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.set_allow_commands(true);
        game.run_command("reload");
        assert!(game.adv.tree.find_id("minecraft:story/root").is_some());
        game.run_command("advancement grant guest12 only minecraft:story/root");
        game.run_command("advancement grant guest12 only minecraft:story/root");
        assert_eq!(*heard.lock().unwrap(), ["guest12 minecraft:story/root"]);
    });
}

/// `player_stonecutter_recipe_select`: a guest picking a recipe at a stonecutter with stone in it
/// gets that recipe's result in the output slot, and the mods hear the button.
#[test]
#[ignore = "daily"]
fn a_stonecutter_selection_shows_the_result_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_stonecutter_recipe_select(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerStonecutterRecipeSelectEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.recipe));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let cutter = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stonecutter")
            .unwrap();
        game.world.set(3, 63, 6, cutter).unwrap();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:stone", 8));
            })
            .unwrap();
        // The stone goes into the empty hand's first slot through the inventory, so the hand is
        // empty for the use that opens the station.
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [3, 63, 6],
                face: 1,
                cursor: [0.5, 0.5, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        let window = game.lan.as_ref().unwrap().menus[&12]
            .station
            .as_ref()
            .expect("the stonecutter opened")
            .window;
        let click = |game: &mut Game<'_>, slot: i16| {
            game.lan_guest_packet(
                12,
                S::ContainerClick(play::ContainerClick {
                    container: window,
                    state: 0,
                    slot,
                    button: 0,
                    input: 0,
                    changed: Vec::new(),
                    carried: None,
                }),
            );
        };
        // Hotbar slot 0 is menu slot 29; pick the stack up and put it in the input slot.
        click(game, 29);
        click(game, 0);
        game.lan_guest_packet(
            12,
            S::ContainerButtonClick(play::ContainerButtonClick {
                container: window,
                button: 0,
            }),
        );
        let station = game.lan.as_ref().unwrap().menus[&12]
            .station
            .as_ref()
            .unwrap();
        assert!(
            station.menu.slot(1).is_some(),
            "the selected recipe's result is in the output"
        );
        assert_eq!(heard.lock().unwrap().len(), 1);
    });
}

/// `player_jump`: a guest's accepted jump from the ground gives them upward velocity, and the
/// mods hear it once.
#[test]
#[ignore = "daily"]
fn a_guests_jump_launches_them_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_jump(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerJumpEvent<'_>) {
            self.0.lock().unwrap().push(event.name.to_owned());
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.guest_jump(12, [3.0, 64.0, 5.0], 0.0);
        let hub = &game.lan.as_ref().unwrap().hub;
        let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
        let motion = g.motion.as_ref().expect("the guest has a body");
        assert!(
            motion.velocity.y > 0.3,
            "a jump launches upward: {}",
            motion.velocity.y
        );
        assert_eq!(*heard.lock().unwrap(), ["guest12"]);
    });
}

/// `player_died`: killing a guest tells the mods once, with the death cause when the game knows
/// it, and the guest is dead.
#[test]
#[ignore = "daily"]
fn killing_a_guest_tells_the_mods_once() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_died(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerDiedEvent<'_>) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {:?}", event.player, event.cause));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.set_allow_commands(true);
        assert!(game.run_command("kill guest12"));
        for _ in 0..5 {
            game.tick().unwrap();
        }
        let hub = &game.lan.as_ref().unwrap().hub;
        assert!(hub.guests.iter().find(|g| g.conn == 12).unwrap().dead);
        assert_eq!(heard.lock().unwrap().len(), 1);
        assert!(heard.lock().unwrap()[0].starts_with("12 "));
    });
}

/// `player_shear_entity`: a guest shearing a sheep is asked first; a mod's cancel keeps the wool.
#[test]
#[ignore = "daily"]
fn a_part_cancels_shearing_a_sheep() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_shear_entity(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerShearEntityEvent<'_>,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.name, event.entity_id, event.off_hand
            ));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.mobs.push(horizon_client::mobs::Mob::new(
            77,
            game.res.mob_types().get("minecraft:sheep").unwrap().clone(),
            horizon_core::geometry::Vec3::new(3.0, 64.0, 6.5),
            0.0,
        ));
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:shears", 1))
            })
            .unwrap();
        interact(game, 77);
        assert!(
            !game.mobs[0].extra.sheared,
            "a cancelled shear keeps the wool"
        );
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        interact(game, 77);
        assert!(game.mobs[0].extra.sheared);
        assert_eq!(
            *heard.lock().unwrap(),
            ["guest12 77 false", "guest12 77 false"]
        );
    });
}

/// `player_pick_item`: a creative guest's pick of a block gives its item; a mod's cancel gives
/// nothing.
#[test]
#[ignore = "daily"]
fn a_part_cancels_a_creative_block_pick() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_pick_item(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerPickItemEvent<'_>,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!(
                "{} {} {:?}",
                event.name, event.from_entity, event.pos
            ));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(3, 63, 5, stone).unwrap();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| g.change_game_mode(1))
            .unwrap();
        let has_stone = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
            g.inventory
                .iter()
                .flatten()
                .any(|s| &*s.item == "minecraft:stone")
        };
        let pick = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::PickItemFromBlock(play::PickItemFromBlock {
                    pos: [3, 63, 5],
                    include_data: false,
                }),
            );
        };
        pick(game);
        assert!(!has_stone(game), "a cancelled pick gives nothing");
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        pick(game);
        assert!(has_stone(game));
        assert_eq!(heard.lock().unwrap().len(), 2);
    });
}

/// `player_break_speed`: a guest's dig reads the speed the mods answer. A mod that raises the
/// speed breaks the block at the stop; a mod that cancels leaves it standing, however long the
/// guest digs on.
#[test]
#[ignore = "daily"]
fn a_mod_changes_or_cancels_a_guests_dig_speed() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_break_speed(
            &self,
            _: mod_api::HostSide,
            event: &mut mod_api::PlayerBreakSpeedEvent,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {:?}", event.player, event.pos));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                return mod_api::Flow::Cancel;
            }
            event.new_speed = 1000.0;
            mod_api::Flow::Continue
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        let pos = [3, 63, 5];
        game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
        let dig = |game: &mut Game<'_>, action: i32| {
            game.lan_guest_packet(
                12,
                S::PlayerAction(play::PlayerAction {
                    action,
                    pos,
                    direction: 1,
                    sequence: 1,
                }),
            );
        };
        // Cancelled: the stop does not break it, and the dig never finishes.
        // START is 0, STOP_DESTROY_BLOCK is 3 (2 aborts the dig).
        dig(game, 0);
        dig(game, 3);
        for _ in 0..5 {
            game.tick().unwrap();
        }
        assert_eq!(game.world.block(pos[0], pos[1], pos[2]), stone);
        // Raised: the stop breaks it at once.
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        dig(game, 0);
        dig(game, 3);
        assert_ne!(game.world.block(pos[0], pos[1], pos[2]), stone);
        // Asked at the START's one-hit check, at each of the five ticks of the cancelled dig,
        // at the STOP, then again at the second START and STOP: nine answers in all.
        assert_eq!(heard.lock().unwrap().len(), 9, "asked at each dig step");
    });
}

/// `player_recipe_book_settings_change`: a guest's recipe book flags are stored, and the mods
/// hear a change once; the same flags again change nothing and tell nothing.
#[test]
#[ignore = "daily"]
fn a_guests_recipe_book_change_is_stored_and_told_once() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_recipe_book_settings_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerRecipeBookSettingsChangeEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.player, event.open, event.filtering
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        let change = |game: &mut Game<'_>, open: bool, filtering: bool| {
            // The book settings are read from the guest's inbox by the hub's tick.
            let hub = &mut game.lan.as_mut().unwrap().hub;
            let gi = hub.guests.iter().position(|g| g.conn == 12).unwrap();
            hub.guests.inbox_mut(gi).unwrap().push_back(
                horizon_client::lan::guest::InboxItem::Packet(
                    S::RecipeBookChangeSettings(
                        horizon_protocol::packets::recipes::RecipeBookChangeSettings {
                            book_type: 0,
                            open,
                            filtering,
                        },
                    ),
                    None,
                ),
            );
            game.tick().unwrap();
        };
        let flags = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
            (g.recipe_book.open[0], g.recipe_book.filtering[0])
        };
        change(game, true, false);
        assert_eq!(flags(game), (true, false));
        change(game, true, false);
        assert_eq!(
            heard.lock().unwrap().len(),
            1,
            "an unchanged pair tells nothing"
        );
        change(game, true, true);
        assert_eq!(flags(game), (true, true));
        assert_eq!(*heard.lock().unwrap(), ["12 true false", "12 true true"]);
    });
}

/// `menu_slot_take`: a guest taking the result out of a stonecutter's output slot gets the
/// result, and the mods hear the slot, the menu and the block it is of, with the stack taken.
#[test]
#[ignore = "daily"]
fn a_stonecutter_take_tells_the_mods_the_slot_menu_and_stack() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn menu_slot_take(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::MenuSlotTakeEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {:?} {} {}",
                event.menu,
                event.pos,
                event.slot,
                event.taken.count()
            ));
        }
        fn station_result_take(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::StationResultTakeEvent<'_>,
        ) {
            let inputs: Vec<_> = (event.inputs.iter())
                .map(|s| (mod_api::__private::item_key_id(s.item()), s.count()))
                .collect();
            let (menu, pos) = (event.menu, event.pos);
            self.0
                .lock()
                .unwrap()
                .push(format!("{menu} {pos:?} of {inputs:?}"));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let cutter = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stonecutter")
            .unwrap();
        game.world.set(3, 63, 6, cutter).unwrap();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:stone", 8));
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [3, 63, 6],
                face: 1,
                cursor: [0.5, 0.5, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        let window = game.lan.as_ref().unwrap().menus[&12]
            .station
            .as_ref()
            .expect("the stonecutter opened")
            .window;
        let click = |game: &mut Game<'_>, slot: i16| {
            game.lan_guest_packet(
                12,
                S::ContainerClick(play::ContainerClick {
                    container: window,
                    state: 0,
                    slot,
                    button: 0,
                    input: 0,
                    changed: Vec::new(),
                    carried: None,
                }),
            );
        };
        click(game, 29);
        click(game, 0);
        game.lan_guest_packet(
            12,
            S::ContainerButtonClick(play::ContainerButtonClick {
                container: window,
                button: 0,
            }),
        );
        assert!(
            heard.lock().unwrap().is_empty(),
            "placing and selecting take nothing"
        );
        let result = game.lan.as_ref().unwrap().menus[&12]
            .station
            .as_ref()
            .unwrap()
            .menu
            .slot(1)
            .cloned()
            .expect("the result is in the output");
        click(game, 1);
        let hub = &game.lan.as_ref().unwrap().hub;
        let carried = hub
            .guests
            .iter()
            .find(|g| g.conn == 12)
            .unwrap()
            .carried
            .clone();
        assert_eq!(carried.as_ref().map(|s| s.count), Some(result.count));
        let told = heard.lock().unwrap().clone();
        assert!(
            told.iter().any(|t| t == &format!(
                "minecraft:stonecutter Some([3, 63, 6]) 1 {}",
                result.count
            )),
            "no take of the result told: {told:?}"
        );
        assert_eq!(
            told.last().unwrap(),
            "minecraft:stonecutter Some([3, 63, 6]) of [(Some(\"minecraft:stone\"), 8)]"
        );
    });
}

/// `player_open_sign`: a guest's right click on an editable sign opens its editor for them: the
/// sign now allows only that guest to write, and the mods hear the sign and its side.
#[test]
#[ignore = "daily"]
fn a_guests_click_on_a_sign_opens_its_editor_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_open_sign(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerOpenSignEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {:?} {}", event.name, event.pos, event.front));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let oak = game
            .pack
            .assets
            .registry
            .default_state("minecraft:oak_sign")
            .unwrap();
        let pos = [3, 63, 7];
        game.world.set(pos[0], pos[1], pos[2], oak).unwrap();
        game.world
            .block_entities
            .get_or_insert_with((pos[0], pos[1], pos[2]), || {
                horizon_client::containers::BlockEntity::Sign(Default::default())
            });
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos,
                face: 1,
                cursor: [0.5, 1.0, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        let editor = match game.world.block_entities.get(&(pos[0], pos[1], pos[2])) {
            Some(horizon_client::containers::BlockEntity::Sign(sign)) => sign.allowed_editor,
            other => panic!("no sign at {pos:?}: {other:?}"),
        };
        assert_eq!(
            editor,
            Some(12),
            "the guest may write on the sign it opened"
        );
        assert_eq!(*heard.lock().unwrap(), ["guest12 [3, 63, 7] true"]);
    });
}

/// `mob_effect_expired`: an effect at its last tick is asked first; a mod's cancel holds it on
/// the guest, asked again each tick, and an allowed expiry removes it.
#[test]
#[ignore = "daily"]
fn a_mod_holds_a_guests_expiring_effect_until_it_allows() {
    struct Listen(Heard, Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn mob_effect_expired(
            &self,
            _: &dyn mod_api::Host,
            event: &mut mod_api::MobEffectExpiredEvent,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!("{}", event.amplifier));
            if self.1.load(std::sync::atomic::Ordering::Relaxed) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
    with_listener(Listen(heard.clone(), cancel.clone()), |game| {
        let has_speed = |game: &Game<'_>| {
            let hub = &game.lan.as_ref().unwrap().hub;
            let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
            g.effects.list.iter().any(|e| e.id == "speed")
        };
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.effects
                    .add(horizon_client::effects::EffectInstance::new("speed", 1, 2));
            })
            .unwrap();
        game.tick().unwrap();
        assert!(has_speed(game), "a cancelled expiry keeps the effect");
        game.tick().unwrap();
        assert!(has_speed(game), "still held on the next tick");
        assert!(!heard.lock().unwrap().is_empty());
        cancel.store(false, std::sync::atomic::Ordering::Relaxed);
        game.tick().unwrap();
        assert!(!has_speed(game), "an allowed expiry removes the effect");
        assert!(heard.lock().unwrap().iter().all(|a| a == "2"));
    });
}

/// `player_destroy_item`: a guest's pickaxe with its last point of durability breaks on the
/// block it mines: the slot is empty afterwards, and the mods hear the item and the slot.
#[test]
#[ignore = "daily"]
fn a_guests_tool_that_breaks_on_a_block_is_gone_and_the_mods_hear_it() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_destroy_item(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerDestroyItemEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {} {}", event.name, event.item, event.slot));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        let pos = [3, 63, 5];
        game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
        let selected = game.lan.as_ref().unwrap().hub.guests[0].selected;
        let mut pickaxe = horizon_client::items::ItemStack::new("minecraft:wooden_pickaxe", 1);
        // A wooden pickaxe lasts 59 uses: one more break wears it out.
        pickaxe.damage = 58;
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[selected] = Some(pickaxe.clone());
                g.on_ground = true;
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::PlayerAction(play::PlayerAction {
                action: 0,
                pos,
                direction: 1,
                sequence: 1,
            }),
        );
        // The client releases the button at the end of its dig, 23 ticks for stone and a wooden
        // pickaxe (2 / 1.5 / 30 a tick, a fifth of it off the ground). A STOP before 70 % leaves
        // `delayedDestroyPos`, whose progress counts the dig's start tick, not the ticks spent:
        // it can stand for ever.
        for _ in 0..23 {
            game.tick().unwrap();
        }
        game.lan_guest_packet(
            12,
            S::PlayerAction(play::PlayerAction {
                action: 3,
                pos,
                direction: 1,
                sequence: 2,
            }),
        );
        assert_ne!(
            game.world.block(pos[0], pos[1], pos[2]),
            stone,
            "the stone broke"
        );
        let hub = &game.lan.as_ref().unwrap().hub;
        let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
        assert_eq!(g.inventory[selected], None, "the worn-out pickaxe is gone");
        assert_eq!(
            *heard.lock().unwrap(),
            ["guest12 minecraft:wooden_pickaxe mainhand"]
        );
    });
}

/// `exp_bottle`: a thrown experience bottle breaks where it lands, and the experience it gives
/// (3 to 11) is awarded as orbs there; the mods are told the same amount.
#[test]
#[ignore = "daily"]
fn a_thrown_experience_bottle_breaks_and_its_orbs_appear_where_it_lands() {
    struct Listen(Arc<Mutex<Vec<u32>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn exp_bottle(&self, _: &mut dyn ServerHost, event: &mut mod_api::ExpBottleEvent) {
            self.0.lock().unwrap().push(event.experience);
        }
    }
    let heard = Arc::new(Mutex::new(Vec::new()));
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        for x in 3..=7 {
            for z in 3..=7 {
                game.world.set(x, 63, z, stone).unwrap();
            }
        }
        game.creative = false;
        game.player = Some(
            horizon_client::motion::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::new(5.5, 64.0, 5.5),
            )
            .unwrap(),
        );
        game.previous_position = game.player.as_ref().expect("a player").position;
        game.pitch = 90.0;
        game.use_potion_item(&horizon_client::items::ItemStack::new(
            "minecraft:experience_bottle",
            1,
        ))
        .unwrap();
        for _ in 0..40 {
            game.tick_projectiles_now().unwrap();
        }
        assert!(game.creatures.projectiles.is_empty(), "the bottle landed");
        let told = heard.lock().unwrap().clone();
        assert_eq!(told.len(), 1, "one break, one report");
        assert!((3..=11).contains(&told[0]), "{told:?}");
        let awarded: u32 = game.orbs.iter().map(|o| o.value as u32 * o.count).sum();
        assert_eq!(awarded, told[0], "the orbs hold what the bottle gave");
    });
}

/// `player_velocity`: a guest's jump is synced to their client as its new motion, and the mods
/// hear the velocity that was sent, once; the guest's own motion holds the same upward speed.
#[test]
#[ignore = "daily"]
fn a_guests_synced_motion_is_told_to_the_mods_as_sent() {
    struct Listen(Arc<Mutex<Vec<f64>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_velocity(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerVelocityEvent<'_>,
        ) {
            self.0.lock().unwrap().push(event.velocity[1]);
        }
    }
    let heard = Arc::new(Mutex::new(Vec::new()));
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.guest_jump(12, [3.0, 64.0, 5.0], 0.0);
        // The jump's motion is synced when the guest's velocity was marked, as a hurt marks it.
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                if let Some(body) = g.motion.as_mut() {
                    body.health.sync_velocity = true;
                }
            })
            .unwrap();
        game.tick().unwrap();
        let hub = &game.lan.as_ref().unwrap().hub;
        let g = hub.guests.iter().find(|g| g.conn == 12).unwrap();
        let motion = g.motion.as_ref().expect("the guest has a body");
        let told = heard.lock().unwrap().clone();
        assert_eq!(
            told,
            [motion.velocity.y],
            "the synced motion is the guest's motion"
        );
        assert!(told[0] > 0.0, "{told:?}");
    });
}

/// `player_exp_cooldown_change`: a guest's pickup of an orb at their feet takes the orb and sets
/// their pickup cooldown to two ticks, which the mods hear.
#[test]
#[ignore = "daily"]
fn a_guests_orb_pickup_sets_the_xp_cooldown_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_exp_cooldown_change(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerExpCooldownChangeEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.ticks));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let at = game.lan.as_ref().unwrap().hub.guests[0].position;
        let tag = horizon_core::nbt::Tag::compound([
            ("UUID", horizon_core::nbt::Tag::IntArray(vec![0, 0, 0, 9])),
            (
                "Pos",
                horizon_core::nbt::Tag::List(
                    at.iter()
                        .map(|v| horizon_core::nbt::Tag::Double(v.to_bits()))
                        .collect(),
                ),
            ),
            ("Value", horizon_core::nbt::Tag::Short(3)),
            ("Age", horizon_core::nbt::Tag::Short(0)),
            ("Health", horizon_core::nbt::Tag::Short(5)),
            ("NoGravity", horizon_core::nbt::Tag::Byte(1)),
        ]);
        game.load_orb(tag, Some([0, 0, 0, 9]));
        assert_eq!(game.orbs.len(), 1);
        game.tick().unwrap();
        assert!(game.orbs.is_empty(), "the guest took the orb");
        let hub = &game.lan.as_ref().unwrap().hub;
        assert_eq!(hub.guests[0].conn, 12);
        assert_eq!(game.lan.as_ref().unwrap().play[&12].xp_delay, 2);
        assert_eq!(*heard.lock().unwrap(), ["guest12 2"]);
    });
}

/// `firework_explode`: a guest's rocket flies, and it explodes once its life is over; the mods
/// hear the rocket and the bursts it had, and the rocket is gone.
#[test]
#[ignore = "daily"]
fn a_guests_rocket_explodes_once_and_the_mods_hear_it() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn firework_explode(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::FireworkExplodeEvent,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.entity, event.bursts));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(3, 63, 5, stone).unwrap();
        let selected = game.lan.as_ref().unwrap().hub.guests[0].selected;
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[selected] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:firework_rocket",
                    1,
                ));
            })
            .unwrap();
        // A rocket launches from a block it is used on (FireworkRocketItem.useOn); used in the
        // air it does nothing unless the player is gliding.
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [3, 63, 5],
                face: 1,
                cursor: [0.5, 1.0, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        game.tick().unwrap();
        assert!(!game.rockets.is_empty(), "the rocket was launched");
        for _ in 0..200 {
            if game.rockets.is_empty() {
                break;
            }
            game.tick().unwrap();
        }
        assert!(game.rockets.is_empty(), "the rocket exploded");
        assert_eq!(heard.lock().unwrap().len(), 1, "one explosion, one report");
    });
}

/// `hopper_inventory_search`: a hopper pushing into the chest below asks the mods which container
/// it searches, and the stack moves into that chest.
#[test]
#[ignore = "daily"]
fn a_hopper_pushing_into_a_chest_tells_the_mods_which_chest() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn hopper_inventory_search(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::HopperInventorySearchEvent,
        ) {
            self.0.lock().unwrap().push(format!(
                "{:?} {:?} {:?}",
                event.hopper, event.container, event.entity
            ));
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods =
        vec![ModEntry::new("coverage", Box::new(Listen(heard.clone())))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
            let base = game
                .pack
                .assets
                .registry
                .default_state("minecraft:hopper")
                .unwrap();
            let facing_down = game.with_props(base, &[("facing", "down")]).unwrap();
            game.world.set(8, 64, 8, facing_down).unwrap();
            let chest = game
                .pack
                .assets
                .registry
                .default_state("minecraft:chest")
                .unwrap();
            game.world.set(8, 63, 8, chest).unwrap();
            game.hoppers
                .insert((8, 64, 8), crate::game::machines::HopperState::default());
            game.world.block_entities.insert(
                (8, 64, 8),
                horizon_client::containers::BlockEntity::Chest(vec![
                    Some(horizon_client::items::ItemStack::new("minecraft:stone", 1)),
                    None,
                    None,
                    None,
                    None,
                ]),
            );
            game.world.block_entities.insert(
                (8, 63, 8),
                horizon_client::containers::BlockEntity::Chest(vec![None; 27]),
            );
            game.tick_hopper((8, 64, 8));
            let Some(horizon_client::containers::BlockEntity::Chest(below)) =
                game.world.block_entities.get(&(8, 63, 8))
            else {
                panic!("the chest is still there");
            };
            let moved: Vec<_> = below
                .iter()
                .flatten()
                .map(|s| (s.item.to_string(), s.count))
                .collect();
            assert_eq!(moved, [("minecraft:stone".to_string(), 1)]);
        });
    });
    assert_eq!(*heard.lock().unwrap(), ["[8, 64, 8] Some([8, 63, 8]) None"]);
}

/// `player_recipe_book_click`: a guest's recipe book asks for a known recipe to be placed in their
/// grid; the mods hear the recipe, and the grid gets its ingredients from the inventory.
#[test]
#[ignore = "daily"]
fn a_guests_recipe_book_click_places_the_recipe_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_recipe_book_click(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerRecipeBookClickEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {} {}", event.name, event.recipe, event.all));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.set_allow_commands(true);
        game.run_command("recipe give guest12 minecraft:stick");
        let display = game
            .res
            .stations()
            .recipe_index
            .display_ids("minecraft:stick")
            .start;
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:oak_planks",
                    2,
                ));
            })
            .unwrap();
        game.lan_guest_packet(
            12,
            S::PlaceRecipe(horizon_protocol::packets::recipes::PlaceRecipe {
                container: 0,
                recipe: display,
                use_max: false,
            }),
        );
        let planks_in_grid: u32 = (1..=4)
            .filter_map(|slot| guest_slot(game, 12, slot))
            .map(|s| s.count)
            .sum();
        assert_eq!(planks_in_grid, 2, "the recipe's planks are in the grid");
        let planks_left: u32 = game
            .lan
            .as_ref()
            .unwrap()
            .hub
            .guests
            .iter()
            .find(|g| g.conn == 12)
            .unwrap()
            .inventory
            .iter()
            .flatten()
            .filter(|s| &*s.item == "minecraft:oak_planks")
            .map(|s| s.count)
            .sum();
        assert_eq!(planks_left, 0, "the planks left the inventory");
        assert_eq!(*heard.lock().unwrap(), ["guest12 minecraft:stick false"]);
    });
}

/// Opens the workstation `block` for guest 12 through a real use packet and returns its window.
fn open_station_block(game: &mut Game<'_>, block: &str) -> i32 {
    game.world
        .chunks
        .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
    let id = game.pack.assets.registry.default_state(block).unwrap();
    game.world.set(3, 63, 6, id).unwrap();
    game.lan_guest_packet(
        12,
        S::UseItemOn(play::UseItemOn {
            hand: 0,
            pos: [3, 63, 6],
            face: 1,
            cursor: [0.5, 0.5, 0.5],
            inside: false,
            world_border: false,
            sequence: 1,
        }),
    );
    game.lan.as_ref().unwrap().menus[&12]
        .station
        .as_ref()
        .unwrap_or_else(|| panic!("{block} did not open"))
        .window
}

fn station_click(game: &mut Game<'_>, window: i32, slot: i16) {
    game.lan_guest_packet(
        12,
        S::ContainerClick(play::ContainerClick {
            container: window,
            state: 0,
            slot,
            button: 0,
            input: 0,
            changed: Vec::new(),
            carried: None,
        }),
    );
}

/// Moves guest 12's whole hotbar stack `hotbar` into the station's own slot `own`
/// (`own_slots` is how many slots the menu has before the player's inventory).
fn station_put(game: &mut Game<'_>, window: i32, own_slots: i16, hotbar: i16, own: i16) {
    station_click(game, window, own_slots + 27 + hotbar);
    station_click(game, window, own);
}

fn station_slot(game: &Game<'_>, slot: usize) -> Stack {
    game.lan.as_ref().unwrap().menus[&12]
        .station
        .as_ref()
        .unwrap()
        .menu
        .slot(slot)
        .cloned()
}

fn guest_levels(game: &Game<'_>) -> i32 {
    let hub = &game.lan.as_ref().unwrap().hub;
    hub.guests.iter().find(|g| g.conn == 12).unwrap().xp_level
}

/// `player_enchant_item`: a guest with levels and lapis who clicks a table's row gets the
/// enchantments the mods are told, in the item, and pays the row's levels and lapis.
#[test]
#[ignore = "daily"]
fn an_enchanting_table_click_enchants_the_item_and_tells_the_mods_what_it_gave() {
    struct Listen(Arc<Mutex<Vec<Vec<(String, u32)>>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_enchant_item(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerEnchantItemEvent<'_>,
        ) {
            self.0.lock().unwrap().push(
                event
                    .enchantments
                    .iter()
                    .map(|(id, level)| (id.to_string(), *level))
                    .collect(),
            );
        }
    }
    let heard = Arc::new(Mutex::new(Vec::new()));
    with_listener(Listen(heard.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.xp_level = 30;
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:diamond_sword",
                    1,
                ));
                g.inventory[1] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:lapis_lazuli",
                    3,
                ));
            })
            .unwrap();
        let window = open_station_block(game, "minecraft:enchanting_table");
        station_put(game, window, 2, 0, 0);
        station_put(game, window, 2, 1, 1);
        let cost = game.lan.as_ref().unwrap().menus[&12]
            .station
            .as_ref()
            .unwrap()
            .menu
            .data[2];
        assert!(cost > 0, "the sword is offered an enchantment on row 2");
        game.lan_guest_packet(
            12,
            S::ContainerButtonClick(play::ContainerButtonClick {
                container: window,
                button: 2,
            }),
        );
        let sword = station_slot(game, 0).expect("the sword stays in the table");
        assert!(!sword.enchantments().is_empty(), "{sword:?}");
        let given: Vec<(String, u32)> = sword
            .enchantments()
            .iter()
            .map(|(id, level)| (id.to_string(), *level))
            .collect();
        assert_eq!(*heard.lock().unwrap(), [given]);
        assert_eq!(station_slot(game, 1), None, "three lapis paid for row 2");
        assert_eq!(guest_levels(game), 27);
    });
}

/// `player_change_beacon_effect`: a guest's SetBeacon with a payment in the beacon's slot and a
/// one-layer pyramid stores speed as the primary power, uses the payment, and tells the mods.
#[test]
#[ignore = "daily"]
fn a_guests_beacon_choice_is_stored_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_change_beacon_effect(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerChangeBeaconEffectEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {:?} {} {}",
                event.name,
                event.pos,
                event.primary.is_some(),
                event.secondary.is_some()
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        // The pyramid's levels are the block entity's (BeaconBlockEntity.levels).
        game.world.block_entities.insert(
            (3, 63, 6),
            horizon_client::containers::BlockEntity::Beacon(Box::new(
                horizon_client::containers::Beacon {
                    levels: 1,
                    ..Default::default()
                },
            )),
        );
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:iron_ingot",
                    2,
                ));
            })
            .unwrap();
        let window = open_station_block(game, "minecraft:beacon");
        station_put(game, window, 1, 0, 0);
        let speed = game
            .lan
            .as_ref()
            .unwrap()
            .hub
            .registry_id("minecraft:mob_effect", "minecraft:speed")
            .expect("speed has a network id");
        game.lan_guest_packet(
            12,
            S::SetBeacon(play::SetBeacon {
                primary: Some(speed),
                secondary: None,
            }),
        );
        let Some(horizon_client::containers::BlockEntity::Beacon(beacon)) =
            game.world.block_entities.get(&(3, 63, 6))
        else {
            panic!("the beacon is still there");
        };
        assert_eq!(beacon.primary.as_deref(), Some("minecraft:speed"));
        assert_eq!(beacon.secondary, None);
        // The payment slot holds one item (PaymentSlot.getMaxStackSize), updateEffects uses it, and
        // the other ingot stayed on the cursor.
        assert_eq!(station_slot(game, 0), None, "the payment was used");
        let hub = &game.lan.as_ref().unwrap().hub;
        let carried = hub
            .guests
            .iter()
            .find(|g| g.conn == 12)
            .unwrap()
            .carried
            .clone();
        assert_eq!(carried.map(|s| s.count), Some(1));
        assert_eq!(*heard.lock().unwrap(), ["guest12 [3, 63, 6] true false"]);
    });
}

/// `player_loom_pattern_select`: a banner and a dye in the loom, then a pattern button, put the
/// patterned banner in the result slot and tell the mods the pattern index.
#[test]
#[ignore = "daily"]
fn a_loom_pattern_button_shows_the_patterned_banner_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_loom_pattern_select(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerLoomPatternSelectEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.pattern));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:white_banner",
                    1,
                ));
                g.inventory[1] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:red_dye",
                    1,
                ));
            })
            .unwrap();
        let window = open_station_block(game, "minecraft:loom");
        station_put(game, window, 4, 0, 0);
        station_put(game, window, 4, 1, 1);
        assert_eq!(station_slot(game, 3), None, "no pattern, no result");
        game.lan_guest_packet(
            12,
            S::ContainerButtonClick(play::ContainerButtonClick {
                container: window,
                button: 2,
            }),
        );
        let result = station_slot(game, 3).expect("the patterned banner is the result");
        assert_eq!(&*result.item, "minecraft:white_banner");
        assert_ne!(Some(&result), station_slot(game, 0).as_ref());
        assert_eq!(*heard.lock().unwrap(), ["guest12 2"]);
    });
}

fn update_guest12(game: &mut Game<'_>, f: impl FnOnce(&mut horizon_client::lan::guest::Guest)) {
    game.lan.as_mut().unwrap().hub.update_guest(12, f).unwrap();
}

fn guest12<R>(game: &Game<'_>, f: impl FnOnce(&horizon_client::lan::guest::Guest) -> R) -> R {
    let hub = &game.lan.as_ref().unwrap().hub;
    f(hub.guests.iter().find(|g| g.conn == 12).unwrap())
}

fn inv0(game: &Game<'_>) -> Stack {
    guest12(game, |g| g.inventory[0].clone())
}

/// Guests the server has finished loading take damage and are tracked (a fresh guest is
/// invulnerable and tracks nothing until its client says it has loaded).
fn loaded_guests(game: &mut Game<'_>) {
    let dimension = game.dim.id().to_owned();
    for conn in [12, 13] {
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(conn, |g| {
                g.loaded = true;
                g.load_timeout = 0;
                g.dimension.clone_from(&dimension);
            })
            .unwrap();
    }
}

fn use_item_packet() -> S {
    S::UseItem(play::UseItem {
        hand: 0,
        sequence: 1,
        yaw: 0.0,
        pitch: 0.0,
    })
}

/// `player_totem`: a hit that would kill a guest holding a totem leaves them alive on 1 health
/// with the totem used up, and the mods are told.
#[test]
#[ignore = "daily"]
fn a_totem_saves_a_guest_from_a_killing_hit_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_totem(&self, _: &mut dyn ServerHost, event: &mut mod_api::PlayerTotemEvent<'_>) {
            self.0.lock().unwrap().push(event.name.to_owned());
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        loaded_guests(game);
        update_guest12(game, |g| {
            g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                "minecraft:totem_of_undying",
                1,
            ));
            g.selected = 0;
        });
        let kill = |game: &mut Game<'_>| {
            game.as_guest(12, |g| {
                g.hurt_player_from(
                    100.0,
                    Some([20.0, 64.0, 5.0]),
                    "minecraft:generic",
                    Some(None),
                    false,
                )
            })
            .unwrap()
        };
        assert!(kill(game), "the hit landed");
        assert!(!guest12(game, |g| g.dead), "the totem saved them");
        assert!(guest12(game, |g| g.health) > 0.0);
        assert_eq!(inv0(game), None, "the totem was used up");
        assert_eq!(*heard.lock().unwrap(), ["guest12"]);
        // Without a totem the same hit kills, once the hurt immunity is over.
        for _ in 0..30 {
            game.tick().unwrap();
        }
        assert!(kill(game), "the second hit landed");
        assert!(guest12(game, |g| g.health <= 0.0));
        assert_eq!(heard.lock().unwrap().len(), 1, "no totem, no report");
    });
}

/// `player_pickup_arrow`: a guest touching an arrow stuck in a block takes it into their
/// inventory, the arrow leaves the world, and the mods are told its id and item.
#[test]
#[ignore = "daily"]
fn a_guest_touching_a_stuck_arrow_picks_it_up_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_pickup_arrow(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerPickupArrowEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {} {}", event.name, event.entity_id, event.item));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(4, 64, 5, stone).unwrap();
        let mut arrow = horizon_client::projectiles::Projectile::new(
            horizon_client::projectiles::ProjectileKind::Arrow {
                base_damage: 2.0,
                critical: false,
                effect: None,
            },
            horizon_core::geometry::Vec3::new(4.1, 64.5, 5.5),
            None,
        );
        arrow.id = 4242;
        let state = arrow.arrow.as_mut().unwrap();
        state.in_ground = true;
        state.shake = 0;
        state.pickup = horizon_client::arrows::Pickup::Allowed;
        game.creatures.projectiles.push(arrow);
        game.tick().unwrap();
        assert!(
            game.creatures.projectiles.iter().all(|p| p.id != 4242),
            "the arrow left the world"
        );
        let arrows: u32 = guest12(game, |g| {
            g.inventory
                .iter()
                .flatten()
                .filter(|s| &*s.item == "minecraft:arrow")
                .map(|s| s.count)
                .sum()
        });
        assert_eq!(arrows, 1);
        assert_eq!(*heard.lock().unwrap(), ["guest12 4242 minecraft:arrow"]);
    });
}

/// `player_unleash_entity`: a guest who tied a lead to a sheep and uses the sheep again unties
/// it: the sheep is free, and the mods hear it once.
#[test]
#[ignore = "daily"]
fn untying_a_lead_frees_the_mob_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_unleash_entity(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerUnleashEntityEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.entity_id));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.mobs.push(horizon_client::mobs::Mob::new(
            77,
            game.res.mob_types().get("minecraft:sheep").unwrap().clone(),
            horizon_core::geometry::Vec3::new(3.0, 64.0, 6.5),
            0.0,
        ));
        update_guest12(game, |g| {
            g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:lead", 1));
            g.selected = 0;
        });
        interact(game, 77);
        assert!(game.mobs[0].extra.leash.is_some(), "the lead was tied");
        assert_eq!(inv0(game), None, "the lead left the hand");
        assert!(heard.lock().unwrap().is_empty(), "tying is not untying");
        interact(game, 77);
        assert!(game.mobs[0].extra.leash.is_none(), "the lead was untied");
        assert_eq!(*heard.lock().unwrap(), ["guest12 77"]);
    });
}

/// `player_elytra_boost`: a gliding guest using a firework rocket launches it attached to them,
/// uses the rocket up, and the mods are told.
#[test]
#[ignore = "daily"]
fn a_gliding_guests_rocket_boosts_them_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_elytra_boost(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerElytraBoostEvent<'_>,
        ) {
            self.0.lock().unwrap().push(event.name.to_owned());
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        update_guest12(game, |g| {
            g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                "minecraft:firework_rocket",
                2,
            ));
            g.selected = 0;
            g.fall_flying = true;
        });
        game.lan_guest_packet(12, use_item_packet());
        assert_eq!(game.rockets.len(), 1, "the rocket was launched");
        assert_eq!(game.rockets[0].guest, Some(12), "it follows the guest");
        assert_eq!(inv0(game).map(|s| s.count), Some(1));
        assert_eq!(*heard.lock().unwrap(), ["guest12"]);
    });
}

/// `player_riptide`: releasing a riptide trident in water launches the guest (spin attack), wears
/// the trident by one, and tells the mods.
#[test]
#[ignore = "daily"]
fn a_riptide_trident_in_water_spins_the_guest_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_riptide(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerRiptideEvent<'_>,
        ) {
            self.0.lock().unwrap().push(event.name.to_owned());
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let mut trident = horizon_client::items::ItemStack::new("minecraft:trident", 1);
        trident
            .data_mut()
            .enchantments
            .push(("minecraft:riptide".into(), 1));
        update_guest12(game, |g| {
            g.inventory[0] = Some(trident.clone());
            g.selected = 0;
        });
        // TridentItem.use refuses a riptide trident out of the water or rain.
        let wet = |game: &mut Game<'_>| {
            game.as_guest(12, |g| {
                g.player.as_mut().unwrap().fluids.was_touching_water = true;
            })
            .unwrap();
        };
        wet(game);
        game.lan_guest_packet(12, use_item_packet());
        for _ in 0..12 {
            game.tick().unwrap();
        }
        assert!(
            game.as_guest(12, |g| g.using.is_some()).unwrap(),
            "the trident is being used"
        );
        wet(game);
        game.lan_guest_packet(
            12,
            S::PlayerAction(play::PlayerAction {
                action: 6,
                pos: [0, 0, 0],
                direction: 0,
                sequence: 0,
            }),
        );
        assert_eq!(*heard.lock().unwrap(), ["guest12"]);
        assert_eq!(
            inv0(game).map(|s| s.damage),
            Some(1),
            "the trident wore by one"
        );
        let spinning = guest12(game, |g| {
            g.motion.as_ref().map(|m| m.auto_spin_attack_ticks)
        });
        assert!(spinning.is_some_and(|t| t > 0), "{spinning:?}");
    });
}

/// `mod_slot_will_change` and `mod_slot_changed`: a mod asks its listeners before writing a slot
/// of its own (the answer says whether it may), then tells them what it wrote.
#[test]
#[ignore = "daily"]
fn a_mods_own_slot_change_is_asked_and_then_told_to_the_listeners() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn mod_slot_will_change(
            &self,
            _: &dyn mod_api::Host,
            event: &mut mod_api::ModSlotWillChangeEvent<'_>,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!(
                "will {} {} {} {} {}",
                event.slot,
                event.index,
                event.cosmetic,
                event.old.is_some(),
                event.source
            ));
            if event.source == "deny" {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
        fn mod_slot_changed(
            &self,
            _: &dyn mod_api::Host,
            event: &mut mod_api::ModSlotChangedEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "changed {} {} {}",
                event.slot,
                event.new.is_some(),
                event.source
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        use crate::game::api_values::TryIntoApi;
        let holder = mod_api::EntityRef::new(game.native_lifecycle.epoch().unwrap(), 12);
        let stone: mod_api::ItemStack = horizon_client::items::ItemStack::new("minecraft:stone", 1)
            .try_into_api()
            .unwrap();
        let host: &mut dyn ServerHost = game;
        let allowed =
            host.mod_slot_will_change(holder, "ring", 2, false, Some(stone.clone()), None, "allow");
        assert!(allowed, "no listener cancelled");
        let denied = host.mod_slot_will_change(holder, "ring", 2, true, None, None, "deny");
        assert!(!denied, "a listener cancelled the change");
        host.mod_slot_changed(holder, "ring", 2, false, None, Some(stone), "allow");
        assert_eq!(
            *heard.lock().unwrap(),
            [
                "will ring 2 false true allow",
                "will ring 2 true false deny",
                "changed ring true allow"
            ]
        );
    });
}

/// What a guest's blocked axe hit did: the shield's cooldown on the victim, and what the mods
/// heard (`player_shield_disable` ticks, `player_item_cooldown` item and ticks).
fn blocked_axe_hit(cancel_cooldown: bool) -> (u32, Vec<String>) {
    struct Listen(Heard, bool);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_shield_disable(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerShieldDisableEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("disable {} {}", event.name, event.ticks));
        }
        fn player_item_cooldown(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerItemCooldownEvent<'_>,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!(
                "cooldown {} {} {}",
                event.name, event.item, event.ticks
            ));
            if self.1 {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let mut cooldown = 0;
    with_listener(Listen(heard.clone(), cancel_cooldown), |game| {
        loaded_guests(game);
        update_guest12(game, |g| {
            g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:shield", 1));
            g.selected = 0;
            g.yaw = 0.0;
            g.position = [3.0, 64.0, 5.0];
        });
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(13, |g| {
                g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                    "minecraft:netherite_axe",
                    1,
                ));
                g.selected = 0;
                g.position = [3.0, 64.0, 6.0];
            })
            .unwrap();
        game.lan_guest_packet(12, use_item_packet());
        for _ in 0..8 {
            game.tick().unwrap();
        }
        game.lan_guest_packet(13, S::Attack(play::Attack { id: 12 }));
        cooldown = game.as_guest(12, |g| g.shield_cooldown).unwrap();
    });
    let heard = std::mem::take(&mut *heard.lock().unwrap());
    (cooldown, heard)
}

/// `player_shield_disable` and `player_item_cooldown`: an axe hit another guest's raised shield
/// blocks disables the shield for the axe's seconds; the mods hear the ticks, and a cancelled
/// cooldown leaves the shield usable.
#[test]
#[ignore = "daily"]
fn an_axe_hit_on_a_blocking_guest_disables_the_shield_unless_a_mod_cancels_the_cooldown() {
    let (cooldown, heard) = blocked_axe_hit(false);
    assert_eq!(
        heard,
        [
            "disable guest12 100".to_string(),
            "cooldown guest12 minecraft:shield 100".to_string()
        ]
    );
    assert!(cooldown > 0, "the shield is on cooldown");
    let (cooldown, heard) = blocked_axe_hit(true);
    assert_eq!(heard.len(), 2, "{heard:?}");
    assert_eq!(cooldown, 0, "the cancelled cooldown never started");
}

/// `player_item_smithed`: taking the smithing table's result gives the guest the upgraded item,
/// uses up the three inputs, and tells the mods the inputs and result.
#[test]
#[ignore = "daily"]
fn taking_a_smithing_result_upgrades_the_item_and_tells_the_mods() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_item_smithed(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerItemSmithedEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {:?} {}",
                event.player_entity_id,
                event.inputs.iter().map(Option::is_some).collect::<Vec<_>>(),
                event.result.count()
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        update_guest12(game, |g| {
            g.inventory[0] = Some(horizon_client::items::ItemStack::new(
                "minecraft:netherite_upgrade_smithing_template",
                1,
            ));
            g.inventory[1] = Some(horizon_client::items::ItemStack::new(
                "minecraft:diamond_sword",
                1,
            ));
            g.inventory[2] = Some(horizon_client::items::ItemStack::new(
                "minecraft:netherite_ingot",
                1,
            ));
        });
        let window = open_station_block(game, "minecraft:smithing_table");
        for (hotbar, own) in [(0, 0), (1, 1), (2, 2)] {
            station_put(game, window, 4, hotbar, own);
        }
        let result = station_slot(game, 3).expect("the upgrade's result is shown");
        assert_eq!(&*result.item, "minecraft:netherite_sword");
        assert!(heard.lock().unwrap().is_empty(), "showing is not taking");
        station_click(game, window, 3);
        let carried = guest12(game, |g| g.carried.clone()).expect("the result is on the cursor");
        assert_eq!(&*carried.item, "minecraft:netherite_sword");
        assert_eq!(
            [0, 1, 2].map(|slot| station_slot(game, slot)),
            [None, None, None],
            "the inputs were used"
        );
        assert_eq!(*heard.lock().unwrap(), ["12 [true, true, true] 1"]);
    });
}

/// `player_start_tracking` and `player_stop_tracking`: a mob that appears near the guests is
/// told to each as it starts being tracked, with its id, uuid and type, and again when it is gone.
#[test]
#[ignore = "daily"]
fn a_mob_entering_and_leaving_is_told_as_tracking_started_and_stopped() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_start_tracking(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerStartTrackingEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "start {} {} {} {}",
                event.name,
                event.entity,
                event.uuid != 0,
                event.kind
            ));
        }
        fn player_stop_tracking(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerStopTrackingEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "stop {} {} {} {}",
                event.name,
                event.entity,
                event.uuid != 0,
                event.kind
            ));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.options.execution_role = crate::game::execution_role::ExecutionRole::DedicatedServer;
        // The tracker pairs only entity types the registries know.
        game.build_registries();
        loaded_guests(game);
        // A client tracks only what is in chunks it was sent.
        for conn in [12, 13] {
            game.lan
                .as_mut()
                .unwrap()
                .hub
                .update_guest(conn, |g| {
                    g.sent_chunks.insert((0, 0));
                })
                .unwrap();
        }
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.mobs.push(horizon_client::mobs::Mob::new(
            77,
            game.res.mob_types().get("minecraft:sheep").unwrap().clone(),
            horizon_core::geometry::Vec3::new(3.0, 64.0, 6.5),
            0.0,
        ));
        for _ in 0..3 {
            game.tick().unwrap();
        }
        let tracked = game.lan.as_ref().unwrap().hub.tracking_ticks();
        let mut started = std::mem::take(&mut *heard.lock().unwrap());
        assert!(tracked.is_some(), "the tracker ran: {started:?}");
        let all = started.clone();
        started.retain(|l| l.ends_with("minecraft:sheep"));
        started.sort();
        assert_eq!(
            started,
            [
                "start guest12 77 true minecraft:sheep",
                "start guest13 77 true minecraft:sheep"
            ],
            "{all:?} {tracked:?}"
        );
        game.mobs.clear();
        for _ in 0..3 {
            game.tick().unwrap();
        }
        let mut stopped = std::mem::take(&mut *heard.lock().unwrap());
        stopped.retain(|l| l.ends_with("minecraft:sheep"));
        stopped.sort();
        assert_eq!(
            stopped,
            [
                "stop guest12 77 true minecraft:sheep",
                "stop guest13 77 true minecraft:sheep"
            ]
        );
    });
}

/// [`with_listener`]'s game with guest 12's outgoing packets kept: `drain` decodes what was sent
/// to it since the last call.
fn with_listener_and_packets(
    listener: impl Hooks + 'static,
    test: impl FnOnce(&mut Game<'_>, &mut dyn FnMut() -> Vec<play::Clientbound>),
) {
    use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
    use horizon_protocol::packets::configuration::ClientInformation;
    use std::sync::atomic::{AtomicI32, AtomicUsize};
    let mods: mod_api::Mods = vec![ModEntry::new("coverage", Box::new(listener))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        crate::game::native_entity_refs::tests::with_game_at(root, |game| {
            let settings = crate::game::lan::LanSettings {
                port: 0,
                guest_commands: false,
                force_game_mode: false,
            };
            let net = NetConfig {
                listen: false,
                announce: false,
                lod_distance: 0,
                ..NetConfig::lan(0, String::new(), 2)
            };
            let config = HubConfig {
                default_game_mode: 0,
                guest_commands: false,
                force_game_mode: false,
                hardcore: false,
                view_distance: 2,
                simulation_distance: 2,
                dimension: game.dim.id().to_owned(),
                allow_flight: true,
                seed: 0,
                max_players: 2,
                integrated: true,
                levels: game.level_shapes,
                level_seeds: game.levels.runtime.seeds(),
            };
            game.lan_host(settings, net, config).unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let mut guest = Guest::new(
                Joined {
                    conn: 12,
                    uuid: 12,
                    name: "guest12".into(),
                    properties: Vec::new(),
                    info: ClientInformation::new(8),
                    brand: "horizon".into(),
                    sender: PlayerSender::new(tx, Arc::new(AtomicUsize::new(0))),
                    latency: Arc::new(AtomicI32::new(0)),
                    address: "127.0.0.1:1".parse().unwrap(),
                    expected: false,
                },
                12,
                [3.0, 64.0, 5.0],
                10,
            );
            guest.placed = true;
            game.lan.as_mut().unwrap().hub.guests.push(guest);
            let mut drain = move || {
                rx.try_iter()
                    .filter_map(|out| match out {
                        horizon_client::lan::Out::Packet(body) => {
                            play::Clientbound::decode(body[0] as i32, &body[1..]).ok()
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            };
            test(game, &mut drain);
        });
    });
}

/// Registers the mod menu type `ext:machine` and a barrel at (3, 63, 6) that opens it.
fn place_machine_barrel(game: &mut Game<'_>) {
    assert!(horizon_client::containers::register_mod_menu_types([(
        "ext:machine".to_owned(),
        1,
        0,
        Vec::new(),
        None,
        None,
    )]));
    game.world
        .chunks
        .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
    let barrel = game
        .pack
        .assets
        .registry
        .default_state("minecraft:barrel")
        .unwrap();
    game.world.set(3, 63, 6, barrel).unwrap();
    game.world.block_entities.set_mod_containers(
        [(
            barrel.0,
            Arc::new(horizon_client::containers::ModContainer {
                slots: 1,
                inputs: vec![0],
                outputs: vec![0],
                faces: std::array::from_fn(|_| vec![0]),
                menu: Some("ext:machine".into()),
            }),
        )]
        .into_iter()
        .collect(),
    );
    game.world.block_entities.insert(
        (3, 63, 6),
        horizon_client::containers::BlockEntity::Mod(Box::new(
            horizon_client::containers::ModBlockEntity::new(
                "ext:machine_entity".into(),
                Default::default(),
            ),
        )),
    );
    game.world
        .block_entities
        .mod_container(barrel.0)
        .expect("the barrel is a mod container");
}

fn open_machine_barrel(game: &mut Game<'_>) {
    assert!(game.lan_open_container(12, (3, 63, 6)));
}

/// `menu_extra_data` and `mod_container_viewers`: a guest opening a mod container block's menu is
/// sent the bytes the mod wrote with the window, and the mods hear the viewers go 0 to 1 and back
/// to 0 as the guest opens and closes it.
#[test]
#[ignore = "daily"]
fn a_mod_container_menu_carries_the_mods_bytes_and_counts_its_viewers() {
    crate::game::in_own_process(
        "game::neoforge_coverage_players_tests::a_mod_container_menu_carries_the_mods_bytes_and_counts_its_viewers",
        a_mod_container_menu_carries_the_mods_bytes_and_counts_its_viewers_isolated,
    );
}

fn a_mod_container_menu_carries_the_mods_bytes_and_counts_its_viewers_isolated() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn menu_extra_data(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::MenuExtraDataEvent<'_>,
        ) -> Option<Vec<u8>> {
            self.0.lock().unwrap().push(format!(
                "extra {} {} {:?}",
                event.menu, event.block, event.pos
            ));
            Some(vec![7, 8, 9])
        }
        fn mod_container_viewers(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::ModContainerViewersEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "viewers {} {:?} {} {}",
                event.dimension, event.pos, event.previous, event.viewers
            ));
        }
    }
    let heard = Heard::default();
    with_listener_and_packets(Listen(heard.clone()), |game, drain| {
        place_machine_barrel(game);
        drain();
        open_machine_barrel(game);
        let window = guest_menu_window(game, 12).expect("the guest has the menu open");
        let menu = guest12(game, |g| g.menu.as_ref().unwrap().registry_id.to_string());
        let extra = drain()
            .into_iter()
            .find_map(|packet| match packet {
                play::Clientbound::CustomPayload(p)
                    if p.channel == horizon_protocol::menu_extra::CHANNEL =>
                {
                    horizon_protocol::menu_extra::decode_legacy(&p.data).ok()
                }
                _ => None,
            })
            .expect("the menu's extra data was sent");
        assert_eq!(
            (extra.window, extra.pos, extra.data),
            (window, Some([3, 63, 6]), vec![7, 8, 9])
        );
        game.tick().unwrap();
        game.lan_guest_packet(
            12,
            S::ContainerClose(play::ContainerClose { container: window }),
        );
        game.tick().unwrap();
        assert_eq!(
            *heard.lock().unwrap(),
            [
                &format!("extra {menu} minecraft:barrel [3, 63, 6]"),
                "viewers minecraft:overworld [3, 63, 6] 0 1",
                "viewers minecraft:overworld [3, 63, 6] 1 0"
            ]
        );
    });
}

/// `player_load_from_file`: a guest who joins with a saved player file has it read and applied
/// before the mods hear of it, with the folder it was read from.
#[test]
#[ignore = "daily"]
fn a_joining_guests_saved_file_is_applied_and_the_mods_hear_its_folder() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_load_from_file(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerLoadFromFileEvent<'_>,
        ) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {}", event.name, event.directory.display()));
        }
    }
    let heard = Heard::default();
    with_listener(Listen(heard.clone()), |game| {
        game.world_root = game.save.root.clone();
        let root = game.world_root.clone();
        update_guest12(game, |g| {
            g.inventory[0] = Some(horizon_client::items::ItemStack::new("minecraft:stone", 3));
        });
        guest12(game, |g| {
            horizon_client::lan::playerdata::save_now(g, &root)
        })
        .unwrap();
        update_guest12(game, |g| {
            g.inventory[0] = None;
            g.placed = false;
        });
        game.lan_guest_joined(12, &[], [0.5, 64.0, 0.5]);
        assert_eq!(
            inv0(game).map(|s| (s.item.to_string(), s.count)),
            Some(("minecraft:stone".to_owned(), 3)),
            "the saved inventory was applied"
        );
        let directory = horizon_client::lan::playerdata::directory(&root);
        assert_eq!(
            *heard.lock().unwrap(),
            [format!("guest12 {}", directory.display())]
        );
    });
}

/// `player_tab_list_name_format`: the name a mod gives the Tab list is the one sent to the
/// clients in the player info update, in place of the game's own.
#[test]
#[ignore = "daily"]
fn a_mod_formats_the_name_the_tab_list_sends() {
    struct Listen;
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_tab_list_name_format(
            &self,
            _: &dyn mod_api::LoopContext,
            event: &mut mod_api::PlayerTabListNameFormatEvent<'_>,
        ) {
            *event.display_name = Some(mod_api::Text::literal(format!("[VIP] {}", event.name)));
        }
    }
    // The hub asks the mods through the client library's hooks.
    crate::entry::install_client_hooks();
    with_listener_and_packets(Listen, |game, drain| {
        drain();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .set_list_name(12, Some(horizon_client::text::Text::literal("Plain")));
        let sent = drain()
            .into_iter()
            .find_map(|packet| match packet {
                play::Clientbound::PlayerInfoUpdate(update) if update.actions == 0x20 => {
                    update.entries.into_iter().next()
                }
                _ => None,
            })
            .expect("the list name update was sent");
        let expected = horizon_client::scoreboard::component_tag(
            &horizon_client::text::Text::literal("[VIP] guest12").component(),
        );
        assert_eq!(sent.display_name, Some(Some(expected)));
    });
}

/// `menu_background` (client): a mod sets the blur radius the game draws a menu with; a radius
/// the game cannot draw (out of 1..=64 or not a number) is ignored.
#[test]
#[ignore = "daily"]
fn a_mod_sets_the_menu_blur_radius_the_game_validates() {
    struct Listen(Arc<Mutex<Option<f32>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn menu_background(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::MenuBackgroundEvent<'_>,
        ) {
            if let Some(radius) = *self.0.lock().unwrap() {
                *event.radius = Some(radius);
            }
        }
    }
    let answer = Arc::new(Mutex::new(None));
    let mods: mod_api::Mods =
        vec![ModEntry::new("coverage", Box::new(Listen(answer.clone())))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.settings.menu_blur = 5;
            assert_eq!(game.menu_blur(), None, "no screen blurs the world");
            for (radius, shown) in [
                (8.0, Some(8.0)),
                (64.0, Some(64.0)),
                (100.0, None),
                (0.5, None),
                (f32::NAN, None),
            ] {
                *answer.lock().unwrap() = Some(radius);
                assert_eq!(game.menu_blur(), shown, "a mod answer of {radius}");
            }
        });
    });
}

/// `register_client_commands`: a client command a mod registers is in the tree the chat box
/// parses with; one that asks for an operator level is left out.
#[test]
#[ignore = "daily"]
fn a_mods_client_command_joins_the_chat_tree_unless_it_needs_a_level() {
    struct Listen;
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn register_client_commands(
            &self,
            _: &mut dyn mod_api::ClientHost,
            event: &mut mod_api::RegisterClientCommandsEvent<'_>,
        ) {
            event
                .commands
                .push(mod_api::Command::new("coverageclient <mode:word>"));
            let mut op = mod_api::Command::new("coverageop");
            op.level = 2;
            event.commands.push(op);
        }
    }
    let mods: mod_api::Mods = vec![ModEntry::new("coverage", Box::new(Listen))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let tree = game.chat_tree_for(None);
            assert!(
                tree.find("coverageclient").is_some(),
                "the mod's command is there"
            );
            assert!(
                tree.find("coverageop").is_none(),
                "a level-2 command is left out"
            );
            assert!(
                tree.find("gamemode").is_some(),
                "the game's own commands stay"
            );
        });
    });
}

/// `calculate_player_turn` (client): a mod changes the sensitivity a grabbed mouse turns the
/// player with, so the same movement turns the view further.
#[test]
#[ignore = "daily"]
fn a_mod_changes_how_far_the_mouse_turns_the_player() {
    struct Listen(Arc<Mutex<Option<f64>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn calculate_player_turn(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::CalculatePlayerTurnEvent,
        ) {
            assert_eq!(event.player_uuid, 42);
            if let Some(sensitivity) = *self.0.lock().unwrap() {
                event.mouse_sensitivity = sensitivity;
            }
        }
    }
    let answer = Arc::new(Mutex::new(None));
    let mods: mod_api::Mods =
        vec![ModEntry::new("coverage", Box::new(Listen(answer.clone())))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let (client, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(client, "TurnTest").unwrap();
            let remote = game.remote.as_mut().unwrap();
            remote.logged_in = true;
            remote.entity_id = 7;
            remote.profile = 42;
            game.title = None;
            game.player = Some(
                horizon_client::motion::PlayerMotion::new(
                    game.motion,
                    horizon_core::geometry::Vec3::ZERO,
                )
                .unwrap(),
            );
            game.screen = crate::game::Screen::Playing;
            game.agent_pointer = true;
            game.settings.sensitivity = 0.5;
            let turned = |game: &mut Game<'_>| {
                game.yaw = 0.0;
                game.mouse.add_motion(10.0, 0.0);
                game.apply_mouse_look();
                game.yaw
            };
            // MouseHandler.turnPlayer: sens = (s * 0.6 + 0.2)^3 * 8, Entity.turn: x * 0.15.
            let expected = |s: f64| (10.0 * ((s * 0.6 + 0.2).powi(3) * 8.0) * 0.15) as f32;
            let plain = turned(game);
            assert!((plain - expected(0.5)).abs() < 0.01, "{plain}");
            *answer.lock().unwrap() = Some(1.0);
            let faster = turned(game);
            assert!((faster - expected(1.0)).abs() < 0.01, "{faster}");
            assert!(faster > plain);
        });
    });
}

/// `export_ended` (client): when a mod's export settles the game tells the mods its request,
/// final state and frames and keeps the status for `export_status`.
#[test]
#[ignore = "daily"]
fn a_finished_mod_export_is_told_to_the_mods_and_kept_as_the_last_status() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn export_ended(
            &self,
            _: &mut dyn mod_api::ClientHost,
            event: &mut mod_api::ExportEndedEvent,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {:?} {}",
                event.request, event.state, event.frames
            ));
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods =
        vec![ModEntry::new("coverage", Box::new(Listen(heard.clone())))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            assert!(game.mod_export_status().is_none());
            let status = mod_api::__private::built::export_status(
                5,
                "clip".to_owned(),
                mod_api::ExportState::Finished,
                [30, 30],
                [640, 360],
                (30, 1),
                1234,
            );
            game.finish_mod_export(status);
            let last = game.mod_export_status().expect("the status is kept");
            assert_eq!(last.request, 5);
            assert_eq!(*heard.lock().unwrap(), ["5 Finished 30"]);
        });
    });
}

/// A guest standing in an End gateway block for a few ticks: what the mods heard and whether the
/// gateway still has no cooldown (a cancelled visit never entered it).
fn gateway_visit(cancel: bool) -> (Vec<String>, bool) {
    struct Listen(Heard, bool);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_teleport_end_gateway(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerTeleportEndGatewayEvent<'_>,
        ) -> mod_api::Flow {
            self.0
                .lock()
                .unwrap()
                .push(format!("{} {:?}", event.name, event.gateway));
            if self.1 {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let mut available = true;
    with_listener(Listen(heard.clone(), cancel), |game| {
        game.options.dedicated = Some(Vec::new());
        loaded_guests(game);
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let gateway = game
            .pack
            .assets
            .registry
            .default_state("minecraft:end_gateway")
            .unwrap();
        game.world.set(3, 64, 5, gateway).unwrap();
        game.world.block_entities.insert(
            (3, 64, 5),
            horizon_client::containers::BlockEntity::EndGateway(Default::default()),
        );
        update_guest12(game, |g| {
            g.previous_position = g.position;
            g.first_good = g.position;
        });
        for _ in 0..5 {
            game.tick().unwrap();
        }
        available = game.gateway_available([3, 64, 5]);
    });
    let heard = std::mem::take(&mut *heard.lock().unwrap());
    (heard, available)
}

/// `player_teleport_end_gateway`: a guest in an End gateway is told to the mods before it takes
/// them; a mod that cancels keeps the gateway unused (no cooldown started).
#[test]
#[ignore = "daily"]
fn a_mod_can_cancel_a_guests_trip_through_an_end_gateway() {
    let (heard, available) = gateway_visit(true);
    assert_eq!(heard[0], "guest12 [3, 64, 5]", "{heard:?}");
    assert!(available, "a cancelled trip never entered the gateway");
    let (heard, available) = gateway_visit(false);
    assert_eq!(heard[0], "guest12 [3, 64, 5]", "{heard:?}");
    assert!(
        !available,
        "the trip entered the gateway and started its cooldown"
    );
}

/// A creative or survival guest landing from a 5-block fall: its health afterwards and what the
/// mods heard of the fall as `player_flyable_fall`.
fn landing(creative: bool) -> (f32, Vec<String>) {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn player_flyable_fall(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerFlyableFallEvent<'_>,
        ) {
            self.0.lock().unwrap().push(format!(
                "{} {} {}",
                event.name, event.distance, event.multiplier
            ));
        }
    }
    let heard = Heard::default();
    let mut health = 0.0;
    // The movement loop asks the mods through the client library's hooks.
    crate::entry::install_client_hooks();
    with_listener(Listen(heard.clone()), |game| {
        use horizon_core::geometry::Vec3;
        loaded_guests(game);
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(3, 63, 5, stone).unwrap();
        let motion =
            horizon_client::motion::PlayerMotion::new(game.motion, Vec3::new(3.5, 64.0, 5.5))
                .unwrap();
        update_guest12(game, |g| {
            g.position = [3.5, 64.0, 5.5];
            g.loaded = true;
            g.moves_from_ground = false;
            g.moves.push(([0.0, -5.0, 0.0], true));
            g.motion = Some(Box::new(motion));
            if creative {
                g.game_mode = 1;
                g.abilities.update_for_mode(1);
            }
        });
        game.guest_server_tick(12);
        health = guest12(game, |g| g.health);
    });
    let heard = std::mem::take(&mut *heard.lock().unwrap());
    (health, heard)
}

/// `player_flyable_fall`: a guest allowed to fly who lands from a fall takes no fall damage and
/// the mods hear the distance; a guest who is not allowed to fly takes the damage and the mods
/// hear nothing.
#[test]
#[ignore = "daily"]
fn a_flying_capable_guest_landing_takes_no_damage_and_tells_the_mods_the_fall() {
    let (health, heard) = landing(true);
    assert_eq!(heard, ["guest12 5 1"], "health {health}");
    assert_eq!(health, 20.0);
    let (health, heard) = landing(false);
    assert!(heard.is_empty(), "{heard:?}");
    assert!(health < 20.0, "the survival guest was hurt: {health}");
}

/// `container_mouse_input_pre` (client): a mouse press on an open container screen is offered
/// to the mods with the menu, button and modifiers; the game drops it when one cancels.
#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_press_on_an_open_container_screen() {
    struct Listen(Heard);
    #[mod_api::__subscriptions]
    impl Hooks for Listen {
        fn container_mouse_input_pre(
            &self,
            _: &mut dyn mod_api::ClientHost,
            event: &mut mod_api::ContainerMouseInputPreEvent,
        ) -> mod_api::Flow {
            self.0.lock().unwrap().push(format!("{:?}", event.input));
            if matches!(
                event.input,
                mod_api::ContainerMouseInput::Button { button: 1, .. }
            ) {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }
    let heard = Heard::default();
    let mods: mod_api::Mods =
        vec![ModEntry::new("coverage", Box::new(Listen(heard.clone())))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let (client, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(client, "MouseTest").unwrap();
            let remote = game.remote.as_mut().unwrap();
            remote.logged_in = true;
            remote.entity_id = 7;
            remote.profile = 42;
            game.title = None;
            game.player = Some(
                horizon_client::motion::PlayerMotion::new(
                    game.motion,
                    horizon_core::geometry::Vec3::ZERO,
                )
                .unwrap(),
            );
            game.screen = crate::game::Screen::Inventory;
            use crate::game::native_hooks::ScreenMousePost as Post;
            let left = Post::Button {
                button: 0,
                pressed: true,
            };
            let right = Post::Button {
                button: 1,
                pressed: true,
            };
            assert!(
                !game.container_mouse_input_pre(&left),
                "a left press goes through"
            );
            assert!(
                game.container_mouse_input_pre(&right),
                "a cancelled press is dropped"
            );
            assert_eq!(
                *heard.lock().unwrap(),
                [
                    "Button { button: 0, pressed: true }",
                    "Button { button: 1, pressed: true }"
                ]
            );
        });
    });
}

/// `menu_dragging_stack` (client): while a quick craft drag spreads the carried stack over two
/// slots, the read is the carried item with the count the covered slots left in hand;
/// `menu_carried` stays the whole stack, and with no drag there is none.
#[test]
#[ignore = "daily"]
fn the_dragging_stack_is_what_a_split_leaves_in_hand() {
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        use horizon_client::items::ItemStack;
        use mod_api::prelude::ScreensClientHost as Host;
        game.title = None;
        game.screen = crate::game::Screen::Inventory;
        game.carried = Some(ItemStack::new("minecraft:cobblestone", 11));
        assert!(Host::menu_dragging_stack(game).is_none(), "no drag yet");
        // Left button, two main inventory slots: 5 each, 1 stays in hand.
        game.inv_drag = Some((0, vec![9, 10]));
        game.drag_view();
        assert_eq!(Host::menu_dragging_stack(game).unwrap().count(), 1);
        assert_eq!(
            game.carried,
            Some(ItemStack::new("minecraft:cobblestone", 11))
        );
        // Eleven over eleven slots: one each, nothing left to show.
        game.inv_drag = Some((1, (9..20).collect()));
        game.drag_view();
        assert!(Host::menu_dragging_stack(game).is_none());
        game.inv_drag = None;
        assert!(Host::menu_dragging_stack(game).is_none(), "the drag ended");
    });
}

/// `player_spawn_phantoms`: a mod's count replaces the drawn group size, and `Deny` stops the
/// attempt the default open-sky check would have made; the phantoms that stand in the world are what the answer decided.
#[test]
#[ignore = "daily"]
fn a_mod_decides_whether_and_how_many_phantoms_spawn_near_a_player() {
    use horizon_client::mobs::Species;
    type Wanted = Arc<Mutex<(Option<mod_api::PhantomSpawnResult>, Option<i32>)>>;
    struct Answer(Wanted);
    #[mod_api::__subscriptions]
    impl Hooks for Answer {
        fn player_spawn_phantoms(
            &self,
            _: &mut dyn ServerHost,
            event: &mut mod_api::PlayerSpawnPhantomsEvent<'_>,
        ) -> Option<mod_api::PhantomSpawnResult> {
            let (result, count) = *self.0.lock().unwrap();
            if count.is_some() {
                *event.phantoms = count;
            }
            result
        }
    }
    let answer = Wanted::default();
    with_listener(Answer(answer.clone()), |game| {
        game.set_allow_commands(true);
        assert!(game.run_command("difficulty hard"));
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.world.inhabited.insert((0, 0), 3_600_000);
        game.world.day_time = 18000;
        game.player = None;
        let host = game.lan.as_mut().unwrap();
        host.hub
            .update_guest(12, |g| g.position = [2.5, 99.0, 2.5])
            .unwrap();
        host.hub
            .update_guest(13, |g| g.game_mode = horizon_client::lan::guest::SPECTATOR)
            .unwrap();
        for conn in [12, 13] {
            let mut play = crate::game::lan_actions::GuestPlay::default();
            play.stats.custom("time_since_rest", i32::MAX);
            host.play.insert(conn, play);
        }
        let phantoms = |game: &mut Game<'_>| {
            game.mobs.clear();
            // Enough attempts that the difficulty and position draws cannot decide the test.
            for _ in 0..64 {
                game.stats.set_phantom_tick(0);
                game.spawn_phantoms();
                let n = game
                    .mobs
                    .iter()
                    .filter(|m| m.species() == Species::Phantom)
                    .count();
                if n > 0 {
                    return n;
                }
            }
            0
        };
        assert!(
            phantoms(game) > 0,
            "unanswered: the default open-sky check spawns"
        );
        *answer.lock().unwrap() = (Some(mod_api::PhantomSpawnResult::Allow), Some(3));
        assert_eq!(phantoms(game), 3, "the count is the mod's");
        *answer.lock().unwrap() = (Some(mod_api::PhantomSpawnResult::Allow), Some(5));
        assert_eq!(phantoms(game), 5);
        *answer.lock().unwrap() = (Some(mod_api::PhantomSpawnResult::Deny), Some(5));
        assert_eq!(phantoms(game), 0, "Deny stops every attempt");
    });
}

/// `player_stays_on_ground_surface`: the crouch edge backoff asks the mod, so a player who is not
/// crouching but whom the mod says is staying stops at the edge of a one-block platform, while
/// the player the mod leaves alone walks off it.
#[test]
#[ignore = "daily"]
fn a_mod_can_make_an_upright_player_hold_to_a_ledge() {
    use crate::motion::MotionWorld;
    use horizon_client::motion::PlayerMotion;
    use horizon_core::geometry::Vec3;
    use horizon_world::entity_move::MoverType;
    struct Holds;
    #[mod_api::__subscriptions]
    impl Hooks for Holds {
        fn player_stays_on_ground_surface(
            &self,
            _: &dyn mod_api::LoopContext,
            event: &mut mod_api::PlayerStaysOnGroundSurfaceEvent,
        ) {
            event.staying |= event.entity.is_multiple_of(2);
        }
    }
    // The client library asks the mods through the executable's callbacks.
    crate::entry::install_client_hooks();
    with_listener(Holds, |game| {
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.world.set(5, 63, 5, stone).unwrap();
        let walk = |game: &mut Game<'_>, id: i32, shift: bool| {
            let mut player = PlayerMotion::new(game.motion, Vec3::new(5.5, 64.0, 5.5)).unwrap();
            player.entity_id = id;
            player.shift_key_down = shift;
            player.ground.on_ground = true;
            let mut world = MotionWorld {
                entities: &[],
                player: &mut player,
                scene: &mut game.world,
                assets: &game.pack.assets,
                collision_binding: game.collision,
                resources: game.motion,
                health: &game.health_resources,
                tag_items: Some(game.res.items()),
                loop_context: &game.loop_context,
                damage_hooks: &game.damage_hooks,
                block_registries: Some(&game.ui.registries),
            };
            world
                .lid_push(MoverType::SelfMovement, Vec3::new(1.0, 0.0, 0.0))
                .unwrap();
            player.position.x
        };
        // The 0.6 wide player box leaves the one-block platform past x = 6.3 (centre 6.5 unchecked).
        // Upright and left alone: off the platform.
        assert!(walk(game, 31, false) > 6.4);
        // Crouching keeps vanilla's backoff.
        assert!(walk(game, 31, true) < 6.4);
        // Upright but held by the mod: stays on the stone.
        assert!(walk(game, 30, false) < 6.4);
    });
}
