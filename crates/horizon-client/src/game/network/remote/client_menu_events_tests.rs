//! What client mods hear of their own player's uses and open menu: `client_item_used`,
//! `screen_slot_changed`, and the menu's data slots.
use super::border_use_tests::scene;
use super::*;
use horizon_client::items::ItemStack;
use mod_api::{ClientHost, Hooks, InteractionResult, ModEntry};
use std::sync::Mutex;

#[derive(Clone, Default)]
struct Ear(Arc<Mutex<Vec<String>>>);
#[mod_api::__subscriptions]
impl Hooks for Ear {
    fn client_item_used(&self, _: &mut dyn ClientHost, event: &mut mod_api::ClientItemUsedEvent) {
        let result = match event.result {
            InteractionResult::Success => "success",
            InteractionResult::Consume => "consume",
            _ => "other",
        };
        let line = format!("{:?} {result}", event.hand);
        self.0.lock().unwrap().push(line);
    }
    fn screen_slot_changed(
        &self,
        host: &mut dyn ClientHost,
        event: &mut mod_api::ScreenSlotChangedEvent<'_>,
    ) {
        let name = |stack: Option<&mod_api::ItemStack>| {
            stack.map_or("-".to_owned(), |s| {
                let id = mod_api::__private::item_key_id(s.item()).unwrap();
                format!("{} {id}", s.count())
            })
        };
        assert_eq!(
            event.menu.slot(host, event.slot),
            Some(event.new.cloned()),
            "the menu holds it already"
        );
        let line = format!("{} {} > {}", event.slot, name(event.old), name(event.new));
        self.0.lock().unwrap().push(line);
    }
}

fn with_ear(test: impl FnOnce(&mut Game<'_>, &dyn Fn() -> Vec<String>)) {
    let ear = Ear::default();
    let mods = vec![ModEntry::new("ear", Box::new(ear.clone()))];
    mod_platform::testing::with_mods(mods.into(), || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            test(game, &|| std::mem::take(&mut ear.0.lock().unwrap()));
        });
    });
}

/// `Minecraft.startUseItem`: told once, with the hand whose result consumed the action; a FAIL,
/// a PASS of both hands and a click past the border tell nothing.
#[test]
#[ignore = "daily"]
fn a_use_that_acts_is_told_with_its_hand() {
    with_ear(|game, heard| {
        let (_reader, _server) = scene(game);
        let stone = game.pack.assets.registry.default_state("minecraft:stone");
        let air = game.res.facts().air;
        let stack = |id: &str| Some(ItemStack::new(id, 4));
        let mut click = |main: Option<ItemStack>, off: Option<ItemStack>, block: bool| {
            game.world.set(0, 64, 2, stone.unwrap()).unwrap();
            game.world.set(0, 65, 2, air).unwrap();
            (game.inventory[game.selected], game.offhand) = (main, off);
            game.using = None;
            game.forced_hit = block.then_some(crate::game::Hit {
                pos: [0, 64, 2],
                face: [0, 1, 0],
                point: [0.5, 65.0, 2.5],
                inside: false,
            });
            game.tick_hit.set(None);
            game.remote_use(mod_api::InteractionAttempt::Press);
            heard()
        };
        assert_eq!(
            click(stack("minecraft:stone"), None, true),
            ["Main success"]
        );
        let off = click(stack("minecraft:stick"), stack("minecraft:torch"), true);
        assert_eq!(off, ["Off success"]);
        // EndCrystalItem.useOn: FAIL on stone ends the click; the off hand's stone stays.
        let failed = click(
            stack("minecraft:end_crystal"),
            stack("minecraft:stone"),
            true,
        );
        assert!(failed.is_empty(), "{failed:?}");
        let passed = click(stack("minecraft:stick"), None, true);
        assert!(passed.is_empty(), "{passed:?}");
        // BowItem.use without an arrow is a FAIL; a shield is raised (CONSUME).
        let raised = click(stack("minecraft:shield"), None, false);
        assert_eq!(raised, ["Main consume"]);
        game.border.set_center([0.0, -8.0]);
        game.border.set_size(20.0);
        game.forced_hit = Some(crate::game::Hit {
            pos: [0, 64, 2],
            face: [0, 1, 0],
            point: [0.5, 65.0, 2.5],
            inside: false,
        });
        game.inventory[game.selected] = stack("minecraft:stone");
        game.remote_use(mod_api::InteractionAttempt::Press);
        assert!(heard().is_empty(), "beyond the border");
    });
}

/// `AbstractFurnaceMenu`'s four data slots, read as the server sends them, and
/// `ContainerListener.slotChanged` for each packet that changes a slot, two in one tick included.
#[test]
#[ignore = "daily"]
fn an_open_menus_data_and_slots_are_told_as_the_server_sends_them() {
    with_ear(|game, heard| {
        let (_reader, _server) = scene(game);
        let builtin = game.remote.as_ref().unwrap().builtin.clone();
        let id = |registry: &str, name: &str| builtin.get(registry).unwrap().id(name).unwrap();
        game.handle_packet(C::OpenScreen(play::OpenScreen {
            container: 3,
            menu: id("minecraft:menu", "minecraft:furnace"),
            title: horizon_core::nbt::Tag::String("Furnace".into()),
        }))
        .unwrap();
        let player = game.local_player().unwrap();
        let menu = game.player_container_menu(player).unwrap();
        assert_eq!(menu.data(game, 0), Some(0), "nothing sent yet");
        // litTimeRemaining, litTotalTime, cookingTimer, cookingTotalTime.
        for (slot, value) in [(0, 800), (1, 1600), (2, 50), (3, 200)] {
            game.handle_packet(C::ContainerSetData(play::ContainerSetData {
                container: 3,
                id: slot,
                value,
            }))
            .unwrap();
        }
        let data: Vec<_> = (0..5).map(|slot| menu.data(game, slot)).collect();
        assert_eq!(data, [Some(800), Some(1600), Some(50), Some(200), None]);
        assert_eq!(menu.ported_class(game), None);
        horizon_client::containers::set_mod_menu_ported_class(
            "minecraft:furnace",
            "com.example.FurnaceMenu",
        );
        let class = menu.ported_class(game);
        assert_eq!(class.as_deref(), Some("com.example.FurnaceMenu"));

        heard();
        let coal = Some(Stack::new(id("minecraft:item", "minecraft:coal"), 5));
        let mut set = |item: Option<Stack>| {
            game.handle_packet(C::ContainerSetSlot(play::ContainerSetSlot {
                container: 3,
                state: 1,
                slot: 1,
                item,
            }))
            .unwrap();
        };
        // The same stack is no change (`ItemStack.matches`).
        for item in [coal.clone(), coal.clone(), None, coal] {
            set(item);
        }
        assert_eq!(
            heard(),
            [
                "1 - > 5 minecraft:coal",
                "1 5 minecraft:coal > -",
                "1 - > 5 minecraft:coal"
            ]
        );
        game.handle_packet(C::ContainerClose(play::ContainerClose { container: 3 }))
            .unwrap();
        assert_eq!(menu.data(game, 0), None, "closed");
    });
}
