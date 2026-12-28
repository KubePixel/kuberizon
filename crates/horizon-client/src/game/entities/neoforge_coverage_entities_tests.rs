#![cfg(test)]
//! Behaviour tests for the entity and living-entity hooks that had none (the package
//! `docs/design/mod-api/test-packages/entities.md`): a test mod listens through the real route,
//! the engine runs its own code path, and each test asserts what the engine did with the answer.
use super::Game;
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::{items::ItemStack, motion::PlayerMotion};
use horizon_core::geometry::Vec3;
use mod_api::{Flow, Hooks, ServerHost};
use std::sync::{Arc, Mutex};

/// Runs `test` in a game whose only mod is `hooks`.
fn with_probe(hooks: impl Hooks + 'static, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("coverage", Box::new(hooks))].into();
    mod_platform::testing::with_mods(mods, || with_game(test));
}

/// A creative player at a fixed spot, still, as the bow tests make one.
fn creative_player(game: &mut Game<'_>) {
    game.creative = true;
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(10.5, 64.0, -3.25)).unwrap());
    game.previous_position = game.player.as_ref().expect("a player").position;
}

// ------------------------------------------------------------------ arrow_loose, entity_shoot_bow

#[derive(Default)]
struct BowLog {
    /// `(has_ammo, charge)` as `arrow_loose` heard it.
    loose: Vec<(bool, i32)>,
    /// The force of each arrow `entity_shoot_bow` reported.
    shots: Vec<f32>,
}
struct BowProbe {
    cancel: bool,
    set_charge: Option<i32>,
    log: Arc<Mutex<BowLog>>,
}
#[mod_api::__subscriptions]
impl Hooks for BowProbe {
    fn arrow_loose(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::ArrowLooseEvent<'_>,
    ) -> Flow {
        self.log
            .lock()
            .unwrap()
            .loose
            .push((event.has_ammo, event.charge));
        if let Some(charge) = self.set_charge {
            event.charge = charge;
        }
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn entity_shoot_bow(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntityShootBowEvent<'_>,
    ) {
        self.log.lock().unwrap().shots.push(event.force);
    }
}

/// Releases a bow drawn for `ticks` with the probe listening; the arrows that left and what the
/// hooks heard.
fn release(cancel: bool, set_charge: Option<i32>, ticks: u32) -> (usize, BowLog) {
    let log = Arc::new(Mutex::new(BowLog::default()));
    let probe = BowProbe {
        cancel,
        set_charge,
        log: log.clone(),
    };
    let mut arrows = 0;
    with_probe(probe, |game| {
        creative_player(game);
        let bow = ItemStack::new("minecraft:bow", 1);
        *game.held_mut() = Some(bow.clone());
        let before = game.creatures.projectiles.len();
        game.release_bow(&bow, ticks);
        arrows = game.creatures.projectiles.len() - before;
    });
    let log = std::mem::take(&mut *log.lock().unwrap());
    (arrows, log)
}

/// `ArrowLooseEvent`: a listener that cancels, or zeroes the charge, keeps the arrow in the quiver
/// (no projectile, no `entity_shoot_bow`); one that raises the charge of a short draw gets a full
/// shot; a plain listener changes nothing, and `entity_shoot_bow` reports the shot's force.
#[test]
#[ignore = "daily"]
fn arrow_loose_decides_whether_the_bow_shoots_and_how_hard() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::arrow_loose_decides_whether_the_bow_shoots_and_how_hard",
        || {
            // A full draw, heard and left alone: one arrow at a power of 3 (power 1 * 3).
            let (arrows, log) = release(false, None, 20);
            assert_eq!(arrows, 1);
            assert_eq!(log.loose, [(true, 20)]);
            assert_eq!(log.shots, [3.0]);
            // Cancelled: nothing leaves the bow.
            let (arrows, log) = release(true, None, 20);
            assert_eq!(arrows, 0);
            assert_eq!(log.loose, [(true, 20)]);
            assert!(log.shots.is_empty());
            // A charge of nothing is under vanilla's minimum power: no shot either.
            let (arrows, log) = release(false, Some(0), 20);
            assert_eq!((arrows, log.shots.len()), (0, 0));
            // A two-tick draw is too weak for vanilla; the listener makes it a full one.
            let (arrows, log) = release(false, None, 2);
            assert_eq!((arrows, log.shots.len()), (0, 0));
            let (arrows, log) = release(false, Some(20), 2);
            assert_eq!((arrows, log.shots), (1, vec![3.0]));
        },
    );
}

// ------------------------------------------------------------------ spawn_change

struct SpawnProbe(Arc<Mutex<Vec<([i32; 3], [f32; 2])>>>);
#[mod_api::__subscriptions]
impl Hooks for SpawnProbe {
    fn spawn_change(&self, _: &mut dyn ServerHost, event: &mut mod_api::SpawnChangeEvent) {
        self.0.lock().unwrap().push((event.pos, event.angle));
    }
}

/// The world's spawn moves (the `setworldspawn` command's route): the level records it and a
/// listener hears the new point, with the yaw wrapped as the engine stores it.
#[test]
#[ignore = "daily"]
fn moving_the_world_spawn_tells_a_listener_the_new_point_and_angle() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut stored = None;
    with_probe(SpawnProbe(heard.clone()), |game| {
        game.set_world_spawn([12, 70, -4], [370.0, 95.0]);
        stored = Some((game.level.world_spawn, game.level.world_spawn_angle));
    });
    assert_eq!(stored, Some((Some([12, 70, -4]), [10.0, 90.0])));
    // Pitch is clamped to 90 and yaw wrapped to (-180, 180] before the hook.
    assert_eq!(*heard.lock().unwrap(), [([12, 70, -4], [10.0, 90.0])]);
}

// ------------------------------------------------------------------ create_spawn_position

#[derive(Default)]
struct CreateProbe {
    cancel: bool,
    heard: Arc<Mutex<Vec<([i32; 3], [f32; 2])>>>,
}
#[mod_api::__subscriptions]
impl Hooks for CreateProbe {
    fn create_spawn_position(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::CreateSpawnPositionEvent<'_>,
    ) -> Flow {
        self.heard
            .lock()
            .unwrap()
            .push((*event.position, *event.rotation));
        if self.cancel {
            *event.position = [100, 80, -40];
            *event.rotation = [45.0, 0.0];
            return Flow::Cancel;
        }
        Flow::Continue
    }
}

/// `LevelEvent.CreateSpawnPosition`, cancelled: the level's spawn is the point the mod set and
/// vanilla's spiral search does not run.
#[test]
#[ignore = "daily"]
fn a_cancelled_create_spawn_position_sets_the_world_spawn_to_the_mods_point() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let probe = CreateProbe {
        cancel: true,
        heard: heard.clone(),
    };
    let mut result = None;
    with_probe(probe, |game| {
        let found = game.find_world_spawn().unwrap();
        result = Some((found, game.level.world_spawn, game.level.world_spawn_angle));
    });
    assert_eq!(
        result,
        Some((Some([100, 80, -40]), Some([100, 80, -40]), [45.0, 0.0]))
    );
    assert_eq!(heard.lock().unwrap().len(), 1);
}

// ------------------------------------------------------------------ mob_effect_remove

struct RemoveProbe {
    cancel: bool,
    amplifiers: Arc<Mutex<Vec<i32>>>,
    removed: Arc<Mutex<Vec<i32>>>,
}
#[mod_api::__subscriptions]
impl Hooks for RemoveProbe {
    fn mob_effect_remove(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::MobEffectRemoveEvent,
    ) -> Flow {
        self.amplifiers.lock().unwrap().push(event.amplifier);
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn mob_effect_removed(&self, _: &mut dyn ServerHost, event: &mut mod_api::MobEffectRemovedEvent) {
        self.removed.lock().unwrap().push(event.amplifier);
    }
}

/// `MobEffectEvent.Remove`: a mod cancelling keeps the player's effect when the game clears it;
/// without a cancel the effect goes, and `mob_effect_removed` tells it after.
#[test]
#[ignore = "daily"]
fn a_mod_can_keep_an_effect_the_game_removes() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_can_keep_an_effect_the_game_removes",
        || {
            for cancel in [true, false] {
                let amplifiers = Arc::new(Mutex::new(Vec::new()));
                let removed = Arc::new(Mutex::new(Vec::new()));
                let probe = RemoveProbe {
                    cancel,
                    amplifiers: amplifiers.clone(),
                    removed: removed.clone(),
                };
                let mut left = 0;
                with_probe(probe, |game| {
                    creative_player(game);
                    game.add_player_effect(horizon_client::effects::EffectInstance::new(
                        "speed", 600, 1,
                    ));
                    assert_eq!(game.potions.effects.list.len(), 1);
                    game.remove_player_effects(None);
                    left = game.potions.effects.list.len();
                });
                assert_eq!(left, usize::from(cancel), "cancel {cancel}");
                assert_eq!(*amplifiers.lock().unwrap(), [1]);
                let told: &[i32] = if cancel { &[] } else { &[1] };
                assert_eq!(*removed.lock().unwrap(), told, "cancel {cancel}");
            }
        },
    );
}

/// `EffectCommands.clearEffect(s)` goes through `LivingEntity.removeEffect` and
/// `removeAllEffects` for a mob too: a cancel keeps the effect, and its removal is told.
#[test]
#[ignore = "daily"]
fn effect_clear_on_a_mob_asks_and_tells_the_mods() {
    for (cancel, command) in [(true, " minecraft:speed"), (false, " minecraft:speed"), (false, "")] {
        let amplifiers = Arc::new(Mutex::new(Vec::new()));
        let removed = Arc::new(Mutex::new(Vec::new()));
        let probe = RemoveProbe {
            cancel,
            amplifiers: amplifiers.clone(),
            removed: removed.clone(),
        };
        with_probe(probe, |game| {
            game.build_registries();
            game.set_allow_commands(true);
            creative_player(game);
            push_mob(game, 77, "minecraft:cow", [10.5, 64.0, -3.25]);
            game.reset_entity_residency();
            assert!(game.run_command("effect give @e[type=cow] minecraft:speed 30 2"));
            let cleared = game.run_command(&format!("effect clear @e[type=cow]{command}"));
            assert_eq!(cleared, !cancel, "{command}");
            assert_eq!(game.mobs[0].extra.effects.len(), usize::from(cancel), "{command}");
        });
        assert_eq!(*amplifiers.lock().unwrap(), [2], "{command}");
        let told: &[i32] = if cancel { &[] } else { &[2] };
        assert_eq!(*removed.lock().unwrap(), told, "{command}");
    }
}

/// `Entity.setYRot` and `setXRot` turn a boat and a minecart as they do a mob; the pitch is
/// clamped to 90 degrees.
#[test]
#[ignore = "daily"]
fn a_mod_turns_a_boat_and_a_minecart() {
    with_game(|game| {
        let at = Vec3::new(10.5, 64.0, -3.25);
        game.boats
            .push(crate::game::boats::Boat::new(81, "oak".into(), at, 0.0));
        let kind = crate::game::minecarts::CartKind::Rideable;
        game.carts
            .push(crate::game::minecarts::Minecart::new(82, kind, at));
        game.reset_entity_residency();
        for id in [81, 82] {
            let entity = game.entity(id).unwrap();
            assert!(game.entity_set_rotation(entity, 135.0, 100.0));
            assert!(!game.entity_set_rotation(entity, f32::NAN, 0.0));
        }
        let (boat, cart) = (&game.boats[0], &game.carts[0]);
        assert_eq!([boat.yaw, boat.pitch], [135.0, 90.0]);
        assert_eq!([cart.yaw, cart.pitch], [135.0, 90.0]);
    });
}

// ------------------------------------------------------------------ entity_can_glide

struct CanGlideProbe(Arc<Mutex<u32>>);
#[mod_api::__subscriptions]
impl Hooks for CanGlideProbe {
    fn entity_can_glide(
        &self,
        _: &dyn mod_api::Host,
        _: &mut mod_api::EntityCanGlideEvent,
    ) -> Flow {
        *self.0.lock().unwrap() += 1;
        Flow::Cancel
    }
}

/// `EntityElytraEvents.ALLOW`: a mod refusing the glide leaves a player in an elytra unable to
/// glide; without an elytra it is not asked.
#[test]
#[ignore = "daily"]
fn a_mod_can_refuse_a_players_glide() {
    let asked = Arc::new(Mutex::new(0));
    with_probe(CanGlideProbe(asked.clone()), |game| {
        creative_player(game);
        assert!(!game.glider_worn(), "no elytra");
        assert_eq!(*asked.lock().unwrap(), 0, "not asked without a glider");
        game.armor[1] = Some(ItemStack::new("minecraft:elytra", 1));
        assert!(!game.glider_worn(), "the mod refused it");
        assert_eq!(*asked.lock().unwrap(), 1);
    });
    with_game(|game| {
        creative_player(game);
        game.armor[1] = Some(ItemStack::new("minecraft:elytra", 1));
        assert!(game.glider_worn(), "an elytra glides when no mod refuses");
    });
}

// ------------------------------------------------------------------ entity_custom_glide

struct CustomGlideProbe;
#[mod_api::__subscriptions]
impl Hooks for CustomGlideProbe {
    fn entity_custom_glide(&self, _: &dyn mod_api::Host, _: &mut mod_api::EntityCustomGlideEvent) -> Option<bool> {
        Some(true)
    }
}

/// `EntityElytraEvents.CUSTOM`: a mod lets a player with no glider glide.
#[test]
#[ignore = "daily"]
fn a_mod_lets_a_player_glide_without_an_elytra() {
    with_probe(CustomGlideProbe, |game| {
        creative_player(game);
        assert!(game.armor.iter().all(Option::is_none));
        assert!(game.glider_worn(), "the mod's custom glide");
    });
    with_game(|game| {
        creative_player(game);
        assert!(!game.glider_worn(), "no glider and no mod");
    });
}

// ------------------------------------------------------------------ on_equip

struct EquipProbe(Arc<Mutex<Vec<(String, Option<String>)>>>);
#[mod_api::__subscriptions]
impl Hooks for EquipProbe {
    fn on_equip(&self, _: &mut dyn ServerHost, event: &mut mod_api::OnEquipEvent<'_>) {
        let new = event
            .new
            .map(|stack| mod_api::__private::item_key_id(stack.item()).unwrap().to_string());
        self.0.lock().unwrap().push((event.slot.to_string(), new));
    }
}

/// `LivingEntity.onEquipItem`: a player who puts on a helmet is heard with slot and item, and the
/// engine plays the equip sound of the new item; swapping in an identical stack is no change.
#[test]
#[ignore = "daily"]
fn a_player_equipping_armour_is_heard_with_slot_and_item() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut sounds = Vec::new();
    with_probe(EquipProbe(heard.clone()), |game| {
        creative_player(game);
        game.audio.capture = Some(Vec::new());
        let helmet = ItemStack::new("minecraft:iron_helmet", 1);
        game.player_on_equip("head", None, Some(&helmet));
        game.player_on_equip("head", Some(&helmet), Some(&helmet));
        sounds = game
            .audio
            .capture
            .take()
            .unwrap()
            .into_iter()
            .map(|s| s.event)
            .collect();
    });
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            "head".to_string(),
            Some("minecraft:iron_helmet".to_string())
        )]
    );
    assert_eq!(sounds, ["minecraft:item.armor.equip_iron"]);
}

// ------------------------------------------------------------------ mob_effect_added, on_effect_added

#[derive(Default)]
struct EffectLog {
    /// `"on"` for `on_effect_added`, `"added"` for `mob_effect_added`, with the amplifier.
    order: Vec<(&'static str, i32)>,
}
struct AddedProbe(Arc<Mutex<EffectLog>>);
#[mod_api::__subscriptions]
impl Hooks for AddedProbe {
    fn on_effect_added(&self, _: &mut dyn ServerHost, event: &mut mod_api::OnEffectAddedEvent) {
        self.0.lock().unwrap().order.push(("on", event.amplifier));
    }
    fn mob_effect_added(&self, _: &mut dyn ServerHost, event: &mut mod_api::MobEffectAddedEvent) {
        self.0
            .lock()
            .unwrap()
            .order
            .push(("added", event.amplifier));
    }
}

/// A content mod's effect given to the player: the first time `on_effect_added` then
/// `mob_effect_added` hear it; a second add of the same effect (a refresh at another strength) is
/// heard by `mob_effect_added` alone.
#[test]
#[ignore = "daily"]
fn a_content_effect_is_announced_as_added_and_as_started() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_content_effect_is_announced_as_added_and_as_started",
        || {
            use horizon_client::{brewing, effects::EffectInstance};
            assert!(brewing::register_mod_effects_owned([(
                "coverage".into(),
                "test:effect".into(),
                0,
                brewing::Category::Neutral,
                None,
            )]));
            let log = Arc::new(Mutex::new(EffectLog::default()));
            with_probe(AddedProbe(log.clone()), |game| {
                creative_player(game);
                let id = brewing::effect("test:effect").unwrap().id;
                game.add_player_effect(EffectInstance::new(id, 600, 0));
                game.add_player_effect(EffectInstance::new(id, 600, 2));
            });
            assert_eq!(
                log.lock().unwrap().order,
                [("on", 0), ("added", 0), ("added", 2)]
            );
        },
    );
}

// ------------------------------------------------------------------ build_creative_mode_tab_contents

struct TabProbe;
#[mod_api::__subscriptions]
impl Hooks for TabProbe {
    fn build_creative_mode_tab_contents(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::BuildCreativeModeTabContentsEvent<'_>,
    ) {
        if event.tab == "minecraft:ingredients" {
            event.items.push(
                mod_api::ItemStack::new(
                    mod_api::__private::item_key("minecraft:diamond_pickaxe").unwrap(),
                    1,
                )
                .unwrap(),
            );
        }
    }
}

/// A mod's stack for the ingredients tab shows up in that tab (and only there, beside the
/// pickaxe's own tools tab) once the creative screen builds its tabs.
#[test]
#[ignore = "daily"]
fn a_mod_adds_a_stack_to_a_creative_tab() {
    let mut tabs = Vec::new();
    with_probe(TabProbe, |game| {
        game.refresh_creative_tabs();
        let pickaxe = ItemStack::new("minecraft:diamond_pickaxe", 1);
        let headers = game.creative_screen.tab_headers();
        tabs = game
            .creative_screen
            .tabs_containing(&pickaxe)
            .into_iter()
            .map(|i| headers[i].id.clone())
            .collect();
    });
    assert!(
        tabs.contains(&"minecraft:ingredients".to_string()),
        "{tabs:?}"
    );
    assert!(
        tabs.contains(&"minecraft:tools_and_utilities".to_string()),
        "{tabs:?}"
    );
}

/// `ServerHost::creative_tabs`: a server lists the item tabs with their stacks, the operator's
/// only when asked for, and neither the search nor the inventory tab.
#[test]
#[ignore = "daily"]
fn a_server_lists_the_creative_tabs() {
    with_probe(TabProbe, |game| {
        let ids = |tabs: &[mod_api::CreativeTabContents]| -> Vec<String> {
            tabs.iter().map(|t| t.id.clone()).collect()
        };
        let all = game.creative_tabs(true);
        assert!(ids(&all).contains(&"minecraft:op_blocks".to_string()));
        let tabs = game.creative_tabs(false);
        let ids = ids(&tabs);
        assert_eq!(ids[0], "minecraft:building_blocks");
        for absent in ["op_blocks", "search", "inventory", "hotbar"] {
            assert!(!ids.contains(&format!("minecraft:{absent}")), "{absent}");
        }
        assert_eq!(tabs[0].title, "Building Blocks");
        let name = |stack: &mod_api::ItemStack| mod_api::__private::item_key_id(stack.item());
        assert_eq!(name(&tabs[0].icon), Some("minecraft:bricks"));
        assert_eq!(name(&tabs[0].items[0]), Some("minecraft:oak_log"));
        assert!(tabs.iter().all(|t| !t.items.is_empty()));
    });
}

/// A mod whose stacks change with its settings: `rebuild_creative_tabs` asks for them again, where
/// the tabs are otherwise built once (`CreativeModeTabs.tryRebuildTabContents`).
#[test]
#[ignore = "daily"]
fn a_mod_has_the_creative_tabs_built_again() {
    struct Setting(Arc<std::sync::atomic::AtomicBool>);
    #[mod_api::__subscriptions]
    impl Hooks for Setting {
        fn build_creative_mode_tab_contents(
            &self,
            host: &mut dyn mod_api::ClientHost,
            event: &mut mod_api::BuildCreativeModeTabContentsEvent<'_>,
        ) {
            if self.0.load(std::sync::atomic::Ordering::Relaxed) {
                TabProbe.build_creative_mode_tab_contents(host, event);
            }
        }
    }
    let on = Arc::new(std::sync::atomic::AtomicBool::new(false));
    with_probe(Setting(on.clone()), |game| {
        let pickaxe = ItemStack::new("minecraft:diamond_pickaxe", 1);
        let count = |game: &mut Game<'_>| {
            game.refresh_creative_tabs();
            game.creative_screen.tabs_containing(&pickaxe).len()
        };
        let own = count(game);
        on.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(count(game), own, "built once");
        let host: &mut dyn mod_api::ClientHost = game;
        host.rebuild_creative_tabs();
        assert_eq!(count(game), own + 1);
    });
}

/// `CreativeModeTabs.searchTab().getDisplayItems()`, read with the creative screen shut: the
/// building blocks tab's stacks first, and a mod's stack where its tab puts it.
#[test]
#[ignore = "daily"]
fn a_client_mod_reads_the_creative_search_order_and_a_stacks_tooltip() {
    with_probe(TabProbe, |game| {
        let items = game.creative_search_items();
        let at = |id: &str| items.iter().position(|s| *s.item == *id);
        assert_eq!(at("minecraft:oak_log"), Some(0));
        assert_eq!(at("minecraft:oak_wood"), Some(1));
        assert!(at("minecraft:white_wool") < at("minecraft:light_gray_wool"));
        assert!(at("minecraft:light_gray_wool") < at("minecraft:black_wool"));
        assert!(at("minecraft:oak_log") < at("minecraft:diamond_pickaxe"));
        assert_eq!(items.len(), game.creative_screen.search_items().len());

        use crate::game::api_values::{TryIntoApi, TryIntoEngine};
        let mut sword = ItemStack::new("minecraft:iron_sword", 1);
        sword.set_crafting_enchantments(vec![("minecraft:sharpness".into(), 5)]);
        let sword = (&sword).try_into_api().unwrap();
        let host: &dyn mod_api::ClientHost = &*game;
        let lines = mod_api::ItemResource::of(&sword).tooltip(host, false, false).unwrap();
        let mut lines = lines.iter().map(|line| match line {
            mod_api::TooltipElement::Text(text, _) => {
                let text = text.clone().try_into_engine(&());
                text.unwrap().plain()
            }
            _ => String::new(),
        });
        assert_eq!(lines.next().as_deref(), Some("Iron Sword"));
        assert_eq!(lines.next().as_deref(), Some("Sharpness V"));
    });
}

// ------------------------------------------------------------------ anvil_damaged

struct AnvilProbe(Arc<Mutex<Vec<(String, String)>>>);
#[mod_api::__subscriptions]
impl Hooks for AnvilProbe {
    fn anvil_damaged(&self, _: &mut dyn ServerHost, event: &mut mod_api::AnvilDamagedEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.from.to_string(), event.to.to_string()));
    }
}

/// Using an anvil outside creative sometimes wears it (12%): the block changes to the next stage
/// and a listener hears the stage it left and the one it took.
#[test]
#[ignore = "daily"]
fn a_worn_anvil_is_reported_with_both_stages() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut block = String::new();
    with_probe(AnvilProbe(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let anvil = game
            .pack
            .assets
            .registry
            .default_state("minecraft:anvil")
            .unwrap();
        game.world.set(5, 64, 5, anvil).unwrap();
        for _ in 0..500 {
            if game.anvil_used([5, 64, 5], false) || heard.lock().unwrap().len() == 1 {
                break;
            }
        }
        block = game
            .res
            .facts()
            .get(game.world.block(5, 64, 5))
            .name
            .to_string();
    });
    assert_eq!(block, "minecraft:chipped_anvil");
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            "minecraft:anvil".to_string(),
            "minecraft:chipped_anvil".to_string()
        )]
    );
}

// ------------------------------------------------------------------ get_equipment_drop_chance

struct DropChanceProbe {
    set: Option<f32>,
    /// `(original_chance, preserved)` for the main hand, as the hook heard them.
    heard: Arc<Mutex<Vec<(f32, bool)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for DropChanceProbe {
    fn get_equipment_drop_chance(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::GetEquipmentDropChanceEvent<'_>,
    ) {
        if event.slot == mod_api::EquipmentSlot::MainHand {
            self.heard
                .lock()
                .unwrap()
                .push((event.original_chance, event.preserved));
            if let Some(chance) = self.set {
                event.chance = chance;
            }
        }
    }
}

/// A zombie holding an iron sword dies by `command`; `own_chance` is the sword's own drop chance
/// (`None`: the default 8.5%) and `set` what a mod makes of it. The swords on the ground and
/// what the hook heard.
fn sword_after(
    command: &str,
    own_chance: Option<f32>,
    set: Option<f32>,
) -> (usize, Vec<(f32, bool)>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut swords = 0;
    with_probe(
        DropChanceProbe {
            set,
            heard: heard.clone(),
        },
        |game| {
            game.build_registries();
            game.load_server_loot();
            game.set_allow_commands(true);
            game.world
                .chunks
                .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
            game.block_ticks
                .add_empty_chunk(horizon_core::position::ChunkPos::new(0, 0))
                .unwrap();
            push_mob(game, 120, "minecraft:zombie", [8.5, 100.0, 8.5]);
            let i = game.mobs.len() - 1;
            game.mobs[i]
                .extra
                .set_main_hand(Some(Arc::from("minecraft:iron_sword")));
            if let Some(chance) = own_chance {
                game.mobs[i].extra.drop_chances = Some(Box::new([chance; 8]));
            }
            assert!(game.run_command(command));
            game.tick_creature_entities().unwrap();
            swords = game
                .dropped
                .iter()
                .filter(|d| &*d.stack.item == "minecraft:iron_sword")
                .count();
        },
    );
    let heard = std::mem::take(&mut *heard.lock().unwrap());
    (swords, heard)
}

/// `Mob.dropCustomDeathLoot`: a sword with a drop chance above 1 is preserved and drops on any
/// death, `/kill` included (its generic_kill hit is a source like any other); the hook is asked
/// first and its chance wins, so a mod setting 0 keeps even a preserved sword. A sword with the
/// default chance drops only after a player kill, whatever chance a mod gives it (no player
/// here).
#[test]
#[ignore = "daily"]
fn a_mod_sets_the_chance_a_dying_mob_drops_its_held_item() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_sets_the_chance_a_dying_mob_drops_its_held_item",
        || {
            // Preserved by its own chance 2.0: dropped by /kill, the hook told so.
            assert_eq!(
                sword_after("kill @e[type=zombie]", Some(2.0), None),
                (1, vec![(2.0, true)])
            );
            // The mod's chance replaces it: 0 keeps the sword, 2 still drops it.
            assert_eq!(
                sword_after("kill @e[type=zombie]", Some(2.0), Some(0.0)).0,
                0
            );
            assert_eq!(
                sword_after("kill @e[type=zombie]", Some(2.0), Some(2.0)).0,
                1
            );
            // Not preserved and not killed by a player: a mod's 1.0 does not make it drop.
            let (swords, heard) = sword_after(
                "damage @e[type=zombie,limit=1] 100 minecraft:magic",
                None,
                Some(1.0),
            );
            assert_eq!(swords, 0);
            assert_eq!(heard, vec![(0.085, false)]);
        },
    );
}

// ------------------------------------------------------------------ living_get_projectile

struct ProjectileProbe(Option<&'static str>);
#[mod_api::__subscriptions]
impl Hooks for ProjectileProbe {
    fn living_get_projectile(
        &self,
        _: mod_api::HostSide<'_>,
        event: &mut mod_api::LivingGetProjectileEvent<'_>,
    ) {
        *event.projectile = self.0.map(|item| {
            mod_api::ItemStack::new(mod_api::__private::item_key(item).unwrap(), 1).unwrap()
        });
    }
}

/// A mod replacing a player's projectile: the bow draws the replacement (and leaves the quiver's
/// arrows alone), and a mod that answers none leaves the bow with no ammunition at all.
#[test]
#[ignore = "daily"]
fn a_mod_replaces_or_removes_the_ammunition_a_player_draws() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_replaces_or_removes_the_ammunition_a_player_draws",
        || {
            for (answer, expect) in [
                (
                    Some("minecraft:spectral_arrow"),
                    Some(("minecraft:spectral_arrow", None)),
                ),
                (None, None),
            ] {
                let mut drawn = None;
                let mut arrows = 0;
                with_probe(ProjectileProbe(answer), |game| {
                    creative_player(game);
                    game.creative = false;
                    game.inventory[9] = Some(ItemStack::new("minecraft:arrow", 4));
                    let bow = ItemStack::new("minecraft:bow", 1);
                    *game.held_mut() = Some(bow.clone());
                    drawn = game
                        .get_projectile(&bow)
                        .map(|ammo| (ammo.stack.item.to_string(), ammo.slot));
                    let before = game.creatures.projectiles.len();
                    game.release_bow(&bow, 20);
                    arrows = game.creatures.projectiles.len() - before;
                    assert_eq!(game.inventory[9].as_ref().map(|s| s.count), Some(4));
                });
                assert_eq!(
                    drawn,
                    expect.map(|(item, slot): (&str, Option<usize>)| (item.to_string(), slot))
                );
                assert_eq!(arrows, usize::from(answer.is_some()));
            }
        },
    );
}

// ------------------------------------------------------------------ block_dispense_armor

struct ArmorProbe(Arc<Mutex<Vec<(String, String)>>>);
#[mod_api::__subscriptions]
impl Hooks for ArmorProbe {
    fn block_dispense_armor(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::BlockDispenseArmorEvent<'_>,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((event.item.to_string(), event.target.to_string()));
    }
}

/// A dispenser facing an armor stand puts a helmet on it: one helmet leaves the stack, the stand
/// wears it, and a listener hears the item and the kind of target.
#[test]
#[ignore = "daily"]
fn a_dispenser_dressing_an_armor_stand_is_reported() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut result = None;
    with_probe(ArmorProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.armor_stands
            .push(horizon_client::entities::ArmorStand::new(
                1,
                Vec3::new(6.5, 64.0, 5.5),
                0.0,
            ));
        let left = game
            .dispense_item(
                (5, 64, 5),
                horizon_core::geometry::Direction::East,
                ItemStack::new("minecraft:iron_helmet", 3),
            )
            .unwrap();
        result = Some((
            left.map(|s| s.count),
            game.armor_stands[0].equipment.iter().flatten().count(),
        ));
    });
    assert_eq!(result, Some((Some(2), 1)));
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            "minecraft:iron_helmet".to_string(),
            "armor_stand".to_string()
        )]
    );
}

// ------------------------------------------------------------------ entity_shoot_bow (crossbow)

/// A crossbow volley reports each arrow with the crossbow's power (3.15).
#[test]
#[ignore = "daily"]
fn a_crossbow_shot_is_reported_with_its_power() {
    let log = Arc::new(Mutex::new(BowLog::default()));
    let probe = BowProbe {
        cancel: false,
        set_charge: None,
        log: log.clone(),
    };
    let mut arrows = 0;
    with_probe(probe, |game| {
        creative_player(game);
        let mut crossbow = ItemStack::new("minecraft:crossbow", 1);
        crossbow.data_mut().charged = vec![ItemStack::new("minecraft:arrow", 1); 2];
        *game.held_mut() = Some(crossbow);
        let before = game.creatures.projectiles.len();
        game.shoot_crossbow();
        arrows = game.creatures.projectiles.len() - before;
    });
    assert_eq!(arrows, 2);
    assert_eq!(log.lock().unwrap().shots, [3.15, 3.15]);
}

// ------------------------------------------------------------------ entity_enter_block

struct EnterProbe(Arc<Mutex<Vec<(u32, String, [i32; 3], String)>>>);
#[mod_api::__subscriptions]
impl Hooks for EnterProbe {
    fn entity_enter_block(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntityEnterBlockEvent<'_>,
    ) {
        self.0.lock().unwrap().push((
            event.entity,
            event.kind.to_string(),
            event.pos,
            event.block.to_string(),
        ));
    }
}

/// A bee that goes into a hive is stored there and gone from the level, and a listener hears the
/// bee, the position and the block it entered; a full hive refuses it and nothing is reported.
#[test]
#[ignore = "daily"]
fn a_bee_entering_a_hive_is_reported_once_stored() {
    use horizon_client::{containers::BlockEntity, mobs::Mob};
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut result = None;
    with_probe(EnterProbe(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let hive = game
            .pack
            .assets
            .registry
            .default_state("minecraft:beehive")
            .unwrap();
        game.world.set(8, 64, 8, hive).unwrap();
        game.world.block_entities.insert(
            (8, 64, 8),
            BlockEntity::Beehive(Box::default()),
        );
        let kind = game.res.mob_types().get("minecraft:bee").unwrap().clone();
        game.mobs
            .push(Mob::new(42, kind, Vec3::new(8.0, 64.0, 8.0), 0.0));
        game.bee_enter_hive(42, [8, 64, 8]);
        let Some(BlockEntity::Beehive(h)) = game.world.block_entities.get(&(8, 64, 8)) else {
            panic!("no hive");
        };
        result = Some((
            h.bees.len(),
            game.mobs.iter().any(|m| m.id == 42 && !m.removed),
        ));
    });
    assert_eq!(result, Some((1, false)));
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            42,
            "minecraft:bee".to_string(),
            [8, 64, 8],
            "minecraft:beehive".to_string()
        )]
    );
}

// ------------------------------------------------------------------ block_shear_entity

struct ShearProbe(Arc<Mutex<Vec<(u32, String)>>>);
#[mod_api::__subscriptions]
impl Hooks for ShearProbe {
    fn block_shear_entity(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::BlockShearEntityEvent<'_>,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((event.entity, event.kind.to_string()));
    }
}

/// A dispenser's shears take the sheep's wool and the listener hears the sheep; a second try on
/// the same (now sheared) sheep shears nothing and is not reported.
#[test]
#[ignore = "daily"]
fn a_dispenser_shearing_a_sheep_is_reported_once() {
    use horizon_client::mobs::Mob;
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut result = None;
    with_probe(ShearProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.load_server_loot();
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let kind = game.res.mob_types().get("minecraft:sheep").unwrap().clone();
        game.mobs
            .push(Mob::new(77, kind, Vec3::new(6.5, 64.0, 5.5), 0.0));
        let first = game.shear_entity((6, 64, 5)).unwrap();
        let wool = game
            .dropped
            .iter()
            .filter(|d| d.stack.item.ends_with("_wool"))
            .map(|d| d.stack.count)
            .sum::<u32>();
        let second = game.shear_entity((6, 64, 5)).unwrap();
        result = Some((first, wool > 0, second));
    });
    assert_eq!(result, Some((true, true, false)));
    assert_eq!(
        *heard.lock().unwrap(),
        [(77, "minecraft:sheep".to_string())]
    );
}

// ------------------------------------------------------------------ entity_drop_item, entity_breed, entity_break_door

#[derive(Default)]
struct MobLog {
    drops: Vec<(u32, String, i32)>,
    breeds: Vec<(u32, u32, Option<u32>)>,
    doors: Vec<(u32, String, [i32; 3])>,
}
struct MobProbe(Arc<Mutex<MobLog>>);
#[mod_api::__subscriptions]
impl Hooks for MobProbe {
    fn entity_drop_item(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntityDropItemEvent<'_>,
    ) {
        self.0
            .lock()
            .unwrap()
            .drops
            .push((event.entity, event.item.to_string(), event.count));
    }
    fn entity_breed(&self, _: &mut dyn ServerHost, event: &mut mod_api::EntityBreedEvent) {
        self.0
            .lock()
            .unwrap()
            .breeds
            .push((event.parent, event.partner, event.child));
    }
    fn entity_break_door(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntityBreakDoorEvent<'_>,
    ) {
        self.0
            .lock()
            .unwrap()
            .doors
            .push((event.entity, event.kind.to_string(), event.pos));
    }
}

fn push_mob(game: &mut Game<'_>, id: u32, kind: &str, at: [f64; 3]) {
    let kind = game.res.mob_types().get(kind).unwrap().clone();
    game.mobs.push(horizon_client::mobs::Mob::new(
        id,
        kind,
        Vec3::new(at[0], at[1], at[2]),
        0.0,
    ));
    game.next_entity = game.next_entity.max(id);
}

/// A mob drops a stack (a fox's berries, a goat's horn): the item entity appears at the mob's
/// drop point, and a listener heard the item and count first.
#[test]
#[ignore = "daily"]
fn a_mobs_dropped_stack_becomes_an_item_and_is_reported() {
    use horizon_client::mobs::MobEvent;
    let log = Arc::new(Mutex::new(MobLog::default()));
    let mut result = None;
    with_probe(MobProbe(log.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        push_mob(game, 60, "minecraft:fox", [8.5, 64.0, 8.5]);
        game.handle_mob_events(vec![MobEvent::DropStack {
            mob: 60,
            stack: ItemStack::new("minecraft:sweet_berries", 3),
            at: [8.5, 64.5, 8.5],
        }])
        .unwrap();
        result = Some(
            game.dropped
                .iter()
                .filter(|d| &*d.stack.item == "minecraft:sweet_berries")
                .map(|d| d.stack.count)
                .sum::<u32>(),
        );
    });
    assert_eq!(result, Some(3));
    assert_eq!(
        log.lock().unwrap().drops,
        [(60, "minecraft:sweet_berries".to_string(), 3)]
    );
}

/// Two cows bred: a calf joins the level, and the listener hears the parents and the child's id.
#[test]
#[ignore = "daily"]
fn a_breeding_adds_the_baby_and_reports_its_id() {
    use horizon_client::mobs::{BreedExperience, MobEvent};
    let log = Arc::new(Mutex::new(MobLog::default()));
    let mut cows = (0, 0);
    with_probe(MobProbe(log.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        push_mob(game, 61, "minecraft:cow", [8.5, 64.0, 8.5]);
        push_mob(game, 62, "minecraft:cow", [9.5, 64.0, 8.5]);
        let count = |g: &Game<'_>| {
            g.mobs
                .iter()
                .filter(|m| m.species() == horizon_client::mobs::Species::Cow)
                .count()
        };
        cows.0 = count(game);
        game.handle_mob_events(vec![MobEvent::Breed {
            parent: 61,
            partner: 62,
            equine: None,
            parent_variant: None,
            wolf_voice: None,
            experience: BreedExperience::Deferred,
        }])
        .unwrap();
        cows.1 = count(game);
    });
    assert_eq!(cows, (2, 3));
    let log = log.lock().unwrap();
    assert_eq!(log.breeds.len(), 1);
    let (parent, partner, child) = log.breeds[0];
    assert_eq!((parent, partner), (61, 62));
    assert!(child.is_some_and(|id| id != 61 && id != 62));
}

/// A zombie breaking a door: the door block is gone and the listener hears who and where.
#[test]
#[ignore = "daily"]
fn a_mob_breaking_a_door_removes_it_and_is_reported() {
    use horizon_client::mobs::MobEvent;
    let log = Arc::new(Mutex::new(MobLog::default()));
    let mut left = String::new();
    with_probe(MobProbe(log.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let door = game
            .pack
            .assets
            .registry
            .default_state("minecraft:oak_door")
            .unwrap();
        game.world.set(8, 64, 8, door).unwrap();
        push_mob(game, 63, "minecraft:zombie", [8.5, 64.0, 9.5]);
        game.handle_mob_events(vec![MobEvent::BreakDoor {
            mob: 63,
            pos: [8, 64, 8],
        }])
        .unwrap();
        left = game
            .res
            .facts()
            .get(game.world.block(8, 64, 8))
            .name
            .to_string();
    });
    assert_eq!(left, "minecraft:air");
    assert_eq!(
        log.lock().unwrap().doors,
        [(63, "minecraft:zombie".to_string(), [8, 64, 8])]
    );
}

// ------------------------------------------------------------------ living_death_message

struct MessageProbe {
    drop_message: bool,
    heard: Arc<Mutex<Vec<(u32, String)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for MessageProbe {
    fn living_death_message(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::LivingDeathMessageEvent<'_>,
    ) {
        self.heard
            .lock()
            .unwrap()
            .push((event.entity, event.kind.to_string()));
        if self.drop_message {
            *event.message = None;
        }
    }
}

/// A tamed wolf dies and its owner (the player of this game) is told, unless a mod sets the
/// message to none: the chat then gets nothing.
#[test]
#[ignore = "daily"]
fn a_mod_can_silence_the_death_message_a_pet_sends_its_owner() {
    for (drop_message, told) in [(false, 1usize), (true, 0)] {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let mut chat = usize::MAX;
        with_probe(
            MessageProbe {
                drop_message,
                heard: heard.clone(),
            },
            |game| {
                creative_player(game);
                game.chat_capture = Some(Vec::new());
                let owner = game.acting_player_uuid();
                game.level.player_uuid = Some(owner);
                push_mob(game, 70, "minecraft:wolf", [8.5, 64.0, 8.5]);
                let i = game.mobs.len() - 1;
                game.mobs[i].extra.tame = true;
                game.mobs[i].extra.owner = Some(owner);
                let wolf = game.mobs[i].clone();
                game.tell_owner_pet_died(&wolf, None);
                chat = game.chat_capture.as_ref().unwrap().len();
            },
        );
        assert_eq!(chat, told, "drop_message {drop_message}");
        assert_eq!(*heard.lock().unwrap(), [(70, "minecraft:wolf".to_string())]);
    }
}

// ------------------------------------------------------------------ living_heal, living_heal_cause

#[derive(Clone, Copy)]
enum HealMode {
    Leave,
    Halve,
    Cancel,
}
struct HealProbe {
    mode: HealMode,
    causes: Arc<Mutex<Vec<(String, f32)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for HealProbe {
    fn living_heal(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingHealEvent,
    ) -> Flow {
        match self.mode {
            HealMode::Leave => Flow::Continue,
            HealMode::Halve => {
                event.amount /= 2.0;
                Flow::Continue
            }
            HealMode::Cancel => Flow::Cancel,
        }
    }
    fn living_heal_cause(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingHealCauseEvent<'_>,
    ) {
        self.causes
            .lock()
            .unwrap()
            .push((event.cause.to_string(), event.amount));
    }
}

/// An instant-health effect heals the player: a mod halving the amount halves the heal, one
/// cancelling it leaves the health alone and no cause is announced; left alone, the cause
/// is "magic" with the full amount.
#[test]
#[ignore = "daily"]
fn a_mod_changes_or_cancels_a_heal_and_hears_why_it_happened() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_changes_or_cancels_a_heal_and_hears_why_it_happened",
        heal_cases,
    );
}

fn heal_cases() {
    crate::entry::install_client_hooks();
    for (mode, health, causes) in [
        (HealMode::Leave, 14.0, vec![("magic".to_string(), 4.0)]),
        (HealMode::Halve, 12.0, vec![("magic".to_string(), 2.0)]),
        (HealMode::Cancel, 10.0, vec![]),
    ] {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let mut now = 0.0;
        with_probe(
            HealProbe {
                mode,
                causes: heard.clone(),
            },
            |game| {
                creative_player(game);
                game.player
                    .as_mut()
                    .unwrap()
                    .set_health(10.0, false)
                    .unwrap();
                game.apply_effect_action(horizon_client::effects::EffectAction::Heal(4.0));
                now = game.player.as_ref().unwrap().health.health();
            },
        );
        assert_eq!(now, health);
        assert_eq!(*heard.lock().unwrap(), causes);
    }
}

// ------------------------------------------------------------------ entities_unload

struct UnloadProbe(Arc<Mutex<Vec<([i32; 2], usize)>>>);
#[mod_api::__subscriptions]
impl Hooks for UnloadProbe {
    fn entities_unload(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntitiesUnloadEvent<'_>,
    ) {
        self.0.lock().unwrap().push((event.chunk, event.count));
    }
}

/// A chunk unloading takes its cows with it (saved and gone from the level) and the listener
/// hears the chunk and how many entities left.
#[test]
#[ignore = "daily"]
fn unloading_a_chunk_removes_its_entities_and_reports_the_count() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut left = usize::MAX;
    with_probe(UnloadProbe(heard.clone()), |game| {
        let chunk = Arc::new(horizon_client::chunk::Chunk::empty(0, 0));
        game.world.chunks.insert((0, 0), chunk.clone());
        push_mob(game, 80, "minecraft:cow", [8.5, 64.0, 8.5]);
        push_mob(game, 81, "minecraft:cow", [9.5, 64.0, 8.5]);
        game.unload_entities(&[chunk]);
        left = game.mobs.iter().filter(|m| !m.removed).count();
    });
    assert_eq!(left, 0);
    assert_eq!(*heard.lock().unwrap(), [([0, 0], 2)]);
}

// ------------------------------------------------------------------ arrow_nock

struct NockProbe {
    cancel: bool,
    heard: Arc<Mutex<Vec<(String, bool)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for NockProbe {
    fn arrow_nock(&self, _: &mut dyn ServerHost, event: &mut mod_api::ArrowNockEvent<'_>) -> Flow {
        let item = mod_api::__private::item_key_id(event.bow.item())
            .unwrap()
            .to_string();
        self.heard.lock().unwrap().push((item, event.has_ammo));
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

/// Using a bow nocks it (the player starts drawing); a mod cancelling the nock keeps the bow
/// from being drawn at all, and a survival player with no arrows is told `has_ammo` false.
#[test]
#[ignore = "daily"]
fn a_mod_cancelling_the_nock_keeps_the_bow_from_being_drawn() {
    // (cancel, creative, drawing afterwards, has_ammo heard)
    for (cancel, creative, drawing, has_ammo) in [
        (false, true, true, true),
        (true, true, false, true),
        (false, false, false, false),
    ] {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let mut now = None;
        with_probe(
            NockProbe {
                cancel,
                heard: heard.clone(),
            },
            |game| {
                creative_player(game);
                game.creative = creative;
                *game.held_mut() = Some(ItemStack::new("minecraft:bow", 1));
                game.use_hand(None).unwrap();
                now = Some(game.using.is_some());
            },
        );
        assert_eq!(now, Some(drawing), "cancel {cancel}, creative {creative}");
        assert_eq!(
            *heard.lock().unwrap(),
            [("minecraft:bow".to_string(), has_ammo)]
        );
    }
}

// ------------------------------------------------------------------ animal_tame, entity_tame

struct TameProbe {
    cancel: bool,
    tamed: Arc<Mutex<Vec<(u32, bool)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for TameProbe {
    fn animal_tame(&self, _: &mut dyn ServerHost, _: &mut mod_api::AnimalTameEvent<'_>) -> Flow {
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn entity_tame(&self, _: &mut dyn ServerHost, event: &mut mod_api::EntityTameEvent<'_>) {
        self.tamed
            .lock()
            .unwrap()
            .push((event.entity, event.owner.is_some()));
    }
}

/// A horse that runs around with a rider is tamed by them: it ends owned and `entity_tame` hears
/// it; a mod cancelling `animal_tame` makes the roll fail, so the horse stays wild and nothing is
/// reported.
#[test]
#[ignore = "daily"]
fn a_mod_cancelling_animal_tame_leaves_the_horse_wild() {
    use horizon_client::mobs::MobEvent;
    for (cancel, tame) in [(false, true), (true, false)] {
        let tamed = Arc::new(Mutex::new(Vec::new()));
        let mut now = None;
        with_probe(
            TameProbe {
                cancel,
                tamed: tamed.clone(),
            },
            |game| {
                creative_player(game);
                push_mob(game, 90, "minecraft:horse", [8.5, 64.0, 8.5]);
                game.mount_event(&MobEvent::Tamed { mob: 90 });
                let horse = game.mobs.iter().find(|m| m.id == 90).unwrap();
                now = Some((horse.extra.tame, horse.extra.owner.is_some()));
            },
        );
        assert_eq!(now, Some((tame, tame)), "cancel {cancel}");
        let expect: Vec<(u32, bool)> = if tame { vec![(90, true)] } else { vec![] };
        assert_eq!(*tamed.lock().unwrap(), expect);
    }
}

// ------------------------------------------------------------------ vehicle_create

struct VehicleProbe(Arc<Mutex<Vec<(String, [f64; 3])>>>);
#[mod_api::__subscriptions]
impl Hooks for VehicleProbe {
    fn vehicle_create(&self, _: &mut dyn ServerHost, event: &mut mod_api::VehicleCreateEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.kind.to_string(), event.pos));
    }
}

/// A dispenser facing a rail places a minecart on it: the cart exists in the level, one minecart
/// leaves the stack, and the listener hears the kind and where it was made.
#[test]
#[ignore = "daily"]
fn a_dispenser_placing_a_minecart_is_reported() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut result = None;
    with_probe(VehicleProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let rail = game
            .pack
            .assets
            .registry
            .default_state("minecraft:rail")
            .unwrap();
        game.world.set(6, 64, 5, rail).unwrap();
        let left = game
            .dispense_item(
                (5, 64, 5),
                horizon_core::geometry::Direction::East,
                ItemStack::new("minecraft:minecart", 2),
            )
            .unwrap();
        result = Some((game.carts.len(), left.map(|s| s.count)));
    });
    assert_eq!(result, Some((1, Some(1))));
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].0, "minecraft:minecart");
    assert!(
        (heard[0].1[0] - 6.5).abs() < 1.2 && (heard[0].1[2] - 5.5).abs() < 1.2,
        "{heard:?}"
    );
}

// ------------------------------------------------------------------ living_drown

#[derive(Clone, Copy)]
enum DrownMode {
    Leave,
    Rewrite,
    Cancel,
    Spare,
}
struct DrownProbe(DrownMode);
#[mod_api::__subscriptions]
impl Hooks for DrownProbe {
    fn living_drown(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingDrownEvent<'_>,
    ) -> Flow {
        match self.0 {
            DrownMode::Leave => Flow::Continue,
            DrownMode::Rewrite => {
                event.damage_amount = 5.0;
                event.bubble_count = 3;
                Flow::Continue
            }
            DrownMode::Cancel => Flow::Cancel,
            DrownMode::Spare => {
                event.is_drowning = false;
                Flow::Continue
            }
        }
    }
}

/// An entity with no air left, one tick before it drowns: vanilla's answer is 2 damage and 8
/// bubbles; a mod can change both, spare the entity, or cancel the whole drowning.
#[test]
#[ignore = "daily"]
fn a_mod_decides_how_an_entity_with_no_air_drowns() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_decides_how_an_entity_with_no_air_drowns",
        || {
            crate::entry::install_client_hooks();
            let breath = horizon_client::breathing::Breath {
                can_breathe: false,
                consume: 1,
                refill: 0,
            };
            for (mode, expect) in [
                (DrownMode::Leave, Some((Some(2.0), 8))),
                (DrownMode::Rewrite, Some((Some(5.0), 3))),
                (DrownMode::Cancel, None),
                (DrownMode::Spare, None),
            ] {
                let mut out = None;
                let mut air = -19;
                with_probe(DrownProbe(mode), |game| {
                    out = horizon_client::breathing::drown(
                        &game.loop_context,
                        7,
                        "minecraft:zombie",
                        &mut air,
                        300,
                        breath,
                        true,
                    )
                    .map(|d| (d.damage, d.bubbles));
                });
                assert_eq!(out, expect);
            }
        },
    );
}

// ------------------------------------------------------------------ mob_spawned

struct SpawnedProbe(Arc<Mutex<Vec<(String, String, bool)>>>);
#[mod_api::__subscriptions]
impl Hooks for SpawnedProbe {
    fn mob_spawned(&self, _: &mut dyn ServerHost, event: &mut mod_api::MobSpawnedEvent<'_>) {
        self.0.lock().unwrap().push((
            event.dimension.to_string(),
            event.kind.to_string(),
            event.natural,
        ));
    }
}

/// A `/summon`ed cow joins the overworld and the listener hears it with `natural` false (the
/// world's own spawning is the only natural source).
#[test]
#[ignore = "daily"]
fn a_summoned_mob_is_reported_as_not_natural() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut cows = 0;
    with_probe(SpawnedProbe(heard.clone()), |game| {
        game.build_registries();
        game.set_allow_commands(true);
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.block_ticks
            .add_empty_chunk(horizon_core::position::ChunkPos::new(0, 0))
            .unwrap();
        assert!(game.run_command("summon cow 8.5 100 8.5"));
        cows = game
            .mobs
            .iter()
            .filter(|m| m.species() == horizon_client::mobs::Species::Cow)
            .count();
    });
    assert_eq!(cows, 1);
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            "minecraft:overworld".to_string(),
            "minecraft:cow".to_string(),
            false
        )]
    );
}

// ------------------------------------------------------------------ potion_brew_pre, potion_brew_post

struct BrewProbe {
    cancel: bool,
    /// The item of slot 0 as `potion_brew_pre` then `potion_brew_post` saw it.
    seen: Arc<Mutex<Vec<(&'static str, Option<String>)>>>,
}
fn slot_zero(stacks: &[Option<mod_api::ItemStack>; 5]) -> Option<String> {
    stacks[0].as_ref().map(|s| {
        mod_api::__private::item_key_id(s.item())
            .unwrap()
            .to_string()
    })
}
#[mod_api::__subscriptions]
impl Hooks for BrewProbe {
    fn potion_brew_pre(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::PotionBrewPreEvent<'_>,
    ) -> Flow {
        self.seen
            .lock()
            .unwrap()
            .push(("pre", slot_zero(event.stacks)));
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn potion_brew_post(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::PotionBrewPostEvent<'_>,
    ) {
        self.seen
            .lock()
            .unwrap()
            .push(("post", slot_zero(event.stacks)));
    }
}

/// A stand that finishes brewing asks the mods first: cancelling keeps the splash potion as it
/// was (and `potion_brew_post` still sees those slots); otherwise dragon's breath turns it into
/// a lingering potion, and the post hook sees the result.
#[test]
#[ignore = "daily"]
fn a_mod_can_cancel_a_brew_and_hears_the_result() {
    use horizon_client::{brewing::BrewingStand, containers::BlockEntity};
    for (cancel, brewed, seen) in [
        (
            true,
            "minecraft:splash_potion",
            vec![
                ("pre", Some("minecraft:splash_potion".to_string())),
                ("post", Some("minecraft:splash_potion".to_string())),
            ],
        ),
        (
            false,
            "minecraft:lingering_potion",
            vec![
                ("pre", Some("minecraft:splash_potion".to_string())),
                ("post", Some("minecraft:lingering_potion".to_string())),
            ],
        ),
    ] {
        let log = Arc::new(Mutex::new(Vec::new()));
        let mut slot = String::new();
        with_probe(
            BrewProbe {
                cancel,
                seen: log.clone(),
            },
            |game| {
                game.world
                    .chunks
                    .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
                let pos = (8, 64, 8);
                let state = game
                    .pack
                    .assets
                    .registry
                    .default_state("minecraft:brewing_stand")
                    .unwrap();
                game.world.set(pos.0, pos.1, pos.2, state).unwrap();
                let items = [
                    Some(
                        ItemStack::new("minecraft:splash_potion", 1)
                            .with_potion("minecraft:awkward"),
                    ),
                    None,
                    None,
                    Some(ItemStack::new("minecraft:dragon_breath", 2)),
                    None,
                ];
                game.world.block_entities.insert(
                    pos,
                    BlockEntity::Brewing(Box::new(BrewingStand {
                        items,
                        brew_time: 1,
                        total_brew_time: 400,
                        fuel: 5,
                        total_fuel: 20,
                        speed: 1.0,
                        ingredient: None,
                        last_bottles: Some([true, false, false]),
                    })),
                );
                game.tick_brewing_stand(pos).unwrap();
                let Some(BlockEntity::Brewing(b)) = game.world.block_entities.get(&pos) else {
                    panic!("no stand");
                };
                slot = b.items[0].as_ref().unwrap().item.to_string();
            },
        );
        assert_eq!(slot, brewed, "cancel {cancel}");
        assert_eq!(*log.lock().unwrap(), seen, "cancel {cancel}");
    }
}

// ------------------------------------------------------------------ entity_damaged_detail

struct DamagedProbe(Arc<Mutex<Vec<(u32, String, String, u32)>>>);
#[mod_api::__subscriptions]
impl Hooks for DamagedProbe {
    fn entity_damaged_detail(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntityDamagedDetailEvent<'_>,
    ) {
        self.0.lock().unwrap().push((
            event.entity,
            event.kind.to_string(),
            event.damage_type.to_string(),
            event.causing,
        ));
    }
}

/// An armor stand broken by fire: the listener hears the damage type, then the stand is gone and
/// the helmet it wore is on the ground.
#[test]
#[ignore = "daily"]
fn a_stand_burnt_out_is_reported_with_its_damage_type_and_drops_its_equipment() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut result = None;
    with_probe(DamagedProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let mut stand =
            horizon_client::entities::ArmorStand::new(5, Vec3::new(8.5, 64.0, 8.5), 0.0);
        stand.equipment[5] = Some(ItemStack::new("minecraft:iron_helmet", 1));
        game.armor_stands.push(stand);
        game.break_armor_stand_by_anything(0, "minecraft:in_fire", 0);
        result = Some((
            game.armor_stands.len(),
            game.dropped
                .iter()
                .any(|d| &*d.stack.item == "minecraft:iron_helmet"),
        ));
    });
    assert_eq!(result, Some((0, true)));
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            5,
            "minecraft:armor_stand".to_string(),
            "minecraft:in_fire".to_string(),
            0
        )]
    );
}

// ------------------------------------------------------------------ mob_effect_added_detail

type DetailRow = (String, Option<i32>, i32, i32, bool, String);
struct DetailProbe(Arc<Mutex<Vec<DetailRow>>>);
#[mod_api::__subscriptions]
impl Hooks for DetailProbe {
    fn mob_effect_added_detail(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::MobEffectAddedDetailEvent<'_>,
    ) {
        self.0.lock().unwrap().push((
            event.effect.to_string(),
            event.entity,
            event.amplifier,
            event.duration,
            event.new,
            event.cause.to_string(),
        ));
    }
}

/// Speed II given to the player by a potion: the listener hears the namespaced effect, strength,
/// duration, the cause, and `new` true; giving it again is heard with `new` false, and the
/// player really has the effect at the new strength.
#[test]
#[ignore = "daily"]
fn an_effect_given_to_the_player_is_reported_with_its_cause_and_newness() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut level = None;
    with_probe(DetailProbe(heard.clone()), |game| {
        creative_player(game);
        use horizon_client::effects::EffectInstance;
        game.add_player_effect_by(EffectInstance::new("speed", 600, 1), "potion");
        game.add_player_effect_by(EffectInstance::new("speed", 1200, 2), "command");
        level = game
            .potions
            .effects
            .get("speed")
            .map(|e| (e.amplifier, e.duration));
    });
    assert_eq!(level, Some((2, 1200)));
    let speed = "minecraft:speed".to_string();
    assert_eq!(
        *heard.lock().unwrap(),
        [
            (speed.clone(), None, 1, 600, true, "potion".to_string()),
            (speed, None, 2, 1200, false, "command".to_string()),
        ]
    );
}

// ------------------------------------------------------------------ trade_with_villager

struct TradeProbe(Arc<Mutex<Vec<(u32, String, String, i32)>>>);
#[mod_api::__subscriptions]
impl Hooks for TradeProbe {
    fn trade_with_villager(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::TradeWithVillagerEvent<'_>,
    ) {
        let result = mod_api::__private::item_key_id(event.offer.result.item())
            .unwrap()
            .to_string();
        self.0.lock().unwrap().push((
            event.merchant,
            event.kind.to_string(),
            result,
            event.offer.uses,
        ));
    }
}

/// A server player's trade with a villager: the listener hears the villager, its type and the
/// live offer (what the player got, the uses already counted); a trade with nobody acting (no
/// server player) is not reported.
#[test]
#[ignore = "daily"]
fn a_trade_with_a_villager_is_reported_with_the_live_offer() {
    use horizon_client::merchant::{ItemCost, MerchantOffer};
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut uses = (0, 0);
    with_probe(TradeProbe(heard.clone()), |game| {
        creative_player(game);
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        push_mob(game, 95, "minecraft:villager", [8.5, 64.0, 8.5]);
        let offer = || MerchantOffer {
            base_cost_a: ItemCost {
                stack: ItemStack::new("minecraft:emerald", 1),
            },
            cost_b: None,
            result: ItemStack::new("minecraft:bread", 6),
            uses: 1,
            max_uses: 12,
            reward_exp: true,
            special_price_diff: 0,
            demand: 0,
            price_multiplier: 0.05,
            xp: 1,
        };
        let mut offers = [offer()];
        game.lan_acting = None;
        game.merchant_traded(Some(95), &mut offers, &[0]);
        uses.0 = heard.lock().unwrap().len();
        game.lan_acting = Some(1);
        game.merchant_traded(Some(95), &mut offers, &[0]);
        uses.1 = heard.lock().unwrap().len();
    });
    assert_eq!(uses, (0, 1));
    assert_eq!(
        *heard.lock().unwrap(),
        [(
            95,
            "minecraft:villager".to_string(),
            "minecraft:bread".to_string(),
            1
        )]
    );
}

// ------------------------------------------------------------------ armor_stand_manipulate

struct ManipulateProbe {
    cancel: bool,
    heard: Arc<Mutex<Vec<(String, i32, String)>>>,
}
#[mod_api::__subscriptions]
impl Hooks for ManipulateProbe {
    fn armor_stand_manipulate(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::ArmorStandManipulateEvent<'_>,
    ) -> Flow {
        self.heard.lock().unwrap().push((
            event.name.to_string(),
            event.stand_id,
            event.slot.to_string(),
        ));
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

/// A server player putting a helmet on an armor stand: the listener hears player, stand and slot
/// first; cancelling leaves the stand bare and the helmet in the hand, otherwise the stand wears
/// it and the hand is empty.
#[test]
#[ignore = "daily"]
fn a_mod_can_stop_a_player_dressing_an_armor_stand() {
    for (cancel, worn, kept) in [(false, true, false), (true, false, true)] {
        let heard = Arc::new(Mutex::new(Vec::new()));
        let mut now = None;
        with_probe(
            ManipulateProbe {
                cancel,
                heard: heard.clone(),
            },
            |game| {
                creative_player(game);
                game.creative = false;
                game.options.dedicated = Some(Vec::new());
                game.lan_acting_uuid = Some(7);
                game.lan_acting_name = Some("Dresser".to_string());
                game.armor_stands
                    .push(horizon_client::entities::ArmorStand::new(
                        9,
                        Vec3::new(10.5, 64.0, -2.25),
                        0.0,
                    ));
                *game.held_mut() = Some(ItemStack::new("minecraft:iron_helmet", 1));
                game.interact_armor_stand(Some(crate::game::InteractTarget {
                    id: 9,
                    location: [0.0, 1.7, 0.0],
                }));
                now = Some((
                    game.armor_stands[0].equipment[5].is_some(),
                    game.held().is_some(),
                ));
            },
        );
        assert_eq!(now, Some((worn, kept)), "cancel {cancel}");
        assert_eq!(
            *heard.lock().unwrap(),
            [("Dresser".to_string(), 9, "head".to_string())]
        );
    }
}

// ------------------------------------------------------------------ living_jump_power, living_jump, living_fall

struct LoopProbe {
    jump_scale: f32,
    cancel_fall: bool,
    jumps: Arc<Mutex<u32>>,
    velocities: Arc<Mutex<Vec<[f64; 3]>>>,
}
#[mod_api::__subscriptions]
impl Hooks for LoopProbe {
    fn living_jump_power(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingJumpPowerEvent<'_>,
    ) {
        event.power *= self.jump_scale;
    }
    fn living_jump(&self, _: &dyn mod_api::LoopContext, event: &mut mod_api::LivingJumpEvent<'_>) {
        if event.kind == "minecraft:player" {
            *self.jumps.lock().unwrap() += 1;
        }
    }
    fn living_jump_velocity(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingJumpVelocityEvent<'_>,
    ) {
        if event.kind == "minecraft:player" {
            self.velocities.lock().unwrap().push(event.velocity);
        }
    }
    fn living_fall(
        &self,
        _: &dyn mod_api::LoopContext,
        _: &mut mod_api::LivingFallEvent<'_>,
    ) -> Flow {
        if self.cancel_fall {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

/// Runs the player's own movement loop: `warmup` ticks standing (or falling) from `start_y`, then
/// `jump_ticks` ticks with the jump key held; the player's height and health afterwards.
fn run_player_loop(
    game: &mut Game<'_>,
    start_y: f64,
    warmup: u32,
    held_ticks: u32,
    held: horizon_client::sprint::Keys,
) -> (Vec3, f32) {
    use horizon_client::{motion::MotionWorld, sprint::Keys};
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
    let mut player = PlayerMotion::new(game.motion, Vec3::new(5.5, start_y, 5.5)).unwrap();
    player.entity_id = 3;
    let mut world = MotionWorld {
        entities: &[],
        player: &mut player,
        scene: &mut game.world,
        assets: &game.pack.assets,
        collision_binding: game.collision,
        resources: game.motion,
        health: &game.health_resources,
        loop_context: &game.loop_context,
        damage_hooks: &game.damage_hooks,
        tag_items: Some(game.res.items()),
        block_registries: Some(&game.pack.block_registries),
    };
    for _ in 0..warmup {
        world.controlled_simulation_tick(Keys::default()).unwrap();
    }
    for _ in 0..held_ticks {
        world.controlled_simulation_tick(held).unwrap();
    }
    (player.position, player.health.health())
}

/// A jump from the ground: a mod doubling `living_jump_power` doubles the first tick's rise, and
/// `living_jump` is heard once for the jump (not while standing).
#[test]
#[ignore = "daily"]
fn a_mod_scales_the_power_of_the_players_jump() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_scales_the_power_of_the_players_jump",
        || {
            crate::entry::install_client_hooks();
            let mut rises = Vec::new();
            let mut lifts = Vec::new();
            for scale in [1.0, 2.0] {
                let jumps = Arc::new(Mutex::new(0));
                let velocities = Arc::new(Mutex::new(Vec::new()));
                let mut y = 0.0;
                with_probe(
                    LoopProbe {
                        jump_scale: scale,
                        cancel_fall: false,
                        jumps: jumps.clone(),
                        velocities: velocities.clone(),
                    },
                    |game| {
                        let jump = horizon_client::sprint::Keys {
                            jump: true,
                            ..Default::default()
                        };
                        y = run_player_loop(game, 64.0, 3, 1, jump).0.y
                    },
                );
                assert_eq!(*jumps.lock().unwrap(), 1, "scale {scale}");
                rises.push(y - 64.0);
                // `living_jump_velocity` hears the same jump with the velocity just written.
                let heard = velocities.lock().unwrap().clone();
                assert_eq!(heard.len(), 1, "scale {scale}: {heard:?}");
                lifts.push(heard[0][1]);
            }
            assert!(lifts[0] > 0.4, "{lifts:?}");
            assert!((lifts[1] / lifts[0] - 2.0).abs() < 0.01, "{lifts:?}");
            assert!(rises[0] > 0.2, "{rises:?}");
            assert!((rises[1] / rises[0] - 2.0).abs() < 0.1, "{rises:?}");
        },
    );
}

/// A fall from 8 blocks hurts the player; a mod cancelling `living_fall` spares them.
#[test]
#[ignore = "daily"]
fn a_mod_cancelling_living_fall_spares_the_player_the_damage() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_cancelling_living_fall_spares_the_player_the_damage",
        || {
            crate::entry::install_client_hooks();
            let mut health = Vec::new();
            for cancel_fall in [false, true] {
                let mut now = 0.0;
                with_probe(
                    LoopProbe {
                        jump_scale: 1.0,
                        cancel_fall,
                        jumps: Arc::default(),
                        velocities: Arc::default(),
                    },
                    |game| {
                        now = run_player_loop(game, 72.0, 40, 0, Default::default()).1
                    },
                );
                health.push(now);
            }
            assert!(health[0] < 20.0, "{health:?}");
            assert_eq!(health[1], 20.0, "{health:?}");
        },
    );
}

// ------------------------------------------------------------------ raid_spawn_wave

struct WaveProbe(Arc<Mutex<Vec<(i32, [i32; 3], i32, usize)>>>);
#[mod_api::__subscriptions]
impl Hooks for WaveProbe {
    fn raid_spawn_wave(&self, _: &mut dyn ServerHost, event: &mut mod_api::RaidSpawnWaveEvent) {
        self.0
            .lock()
            .unwrap()
            .push((event.raid, event.pos, event.wave, event.raiders));
    }
}

/// A raid wave of a pillager, a vindicator and a ravager carrying a witch: four mobs stand at the
/// wave's position, and the listener hears the raid, the position, the wave and 3 raiders (the
/// rider is not counted).
#[test]
#[ignore = "daily"]
fn a_raid_wave_puts_its_raiders_in_the_level_and_is_reported() {
    use horizon_client::raid::{RaiderType, Spawn};
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut kinds = Vec::new();
    with_probe(WaveProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.spawn_wave(
            4,
            [8, 64, 8],
            2,
            &[
                Spawn {
                    kind: RaiderType::Pillager,
                    leader: true,
                    rider: None,
                },
                Spawn {
                    kind: RaiderType::Vindicator,
                    leader: false,
                    rider: None,
                },
                Spawn {
                    kind: RaiderType::Ravager,
                    leader: false,
                    rider: Some(RaiderType::Witch),
                },
            ],
        );
        kinds = game.mobs.iter().map(|m| m.kind.id.to_string()).collect();
        kinds.sort();
    });
    assert_eq!(
        kinds,
        [
            "minecraft:pillager",
            "minecraft:ravager",
            "minecraft:vindicator",
            "minecraft:witch"
        ]
    );
    assert_eq!(*heard.lock().unwrap(), [(4, [8, 64, 8], 2, 3)]);
}

// ------------------------------------------------------------------ target_hit

struct TargetProbe(Arc<Mutex<Vec<([i32; 3], i32)>>>);
#[mod_api::__subscriptions]
impl Hooks for TargetProbe {
    fn target_hit(&self, _: &mut dyn ServerHost, event: &mut mod_api::TargetHitEvent<'_>) {
        self.0.lock().unwrap().push((event.pos, event.strength));
    }
}

/// An arrow flying into a target block powers it: the block's `power` is what the listener was
/// told, and a player's arrow counts it as a target hit statistic.
#[test]
#[ignore = "daily"]
fn an_arrow_hitting_a_target_block_is_reported_with_the_power_it_gave() {
    use horizon_client::{
        mobs::Who,
        projectiles::{Projectile, ProjectileKind},
    };
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut power = String::new();
    let mut stat = 0;
    with_probe(TargetProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        creative_player(game);
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let target = game
            .pack
            .assets
            .registry
            .default_state("minecraft:target")
            .unwrap();
        game.world.set(8, 64, 8, target).unwrap();
        let mut arrow = Projectile::new(
            ProjectileKind::Arrow {
                base_damage: 2.0,
                critical: false,
                effect: None,
            },
            Vec3::new(5.5, 64.5, 8.5),
            Some(Who::Player),
        );
        arrow.shoot_own([1.0, 0.0, 0.0], 3.0, 0.0);
        game.spawn_projectile(arrow, &ItemStack::new("minecraft:arrow", 1));
        for _ in 0..10 {
            game.tick_projectiles_now().unwrap();
            if !heard.lock().unwrap().is_empty() {
                break;
            }
        }
        let state = game
            .pack
            .assets
            .registry
            .state(game.world.block(8, 64, 8))
            .cloned()
            .unwrap();
        power = state.properties.get("power").cloned().unwrap_or_default();
        stat = game.stats.get("custom", "minecraft:target_hit");
    });
    assert_eq!(stat, 1, "a player's arrow counts as a target hit");
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].0, [8, 64, 8]);
    assert!((1..=15).contains(&heard[0].1));
    assert_eq!(power, heard[0].1.to_string());
}

// ------------------------------------------------------------------ living_flying_speed

struct FlySpeedProbe(f32);
#[mod_api::__subscriptions]
impl Hooks for FlySpeedProbe {
    fn living_flying_speed(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::LivingFlyingSpeedEvent<'_>,
    ) {
        event.speed *= self.0;
    }
}

/// A player in the air pushing forward steers with the flying speed (0.02 a tick): a mod tripling
/// it triples how far the first airborne tick carries them.
#[test]
#[ignore = "daily"]
fn a_mod_scales_how_hard_an_airborne_player_steers() {
    crate::game::in_own_process(
        "game::neoforge_coverage_entities_tests::a_mod_scales_how_hard_an_airborne_player_steers",
        || {
            crate::entry::install_client_hooks();
            let mut carried = Vec::new();
            for scale in [1.0, 3.0] {
                let mut moved = 0.0;
                with_probe(FlySpeedProbe(scale), |game| {
                    let forward = horizon_client::sprint::Keys {
                        forward: true,
                        ..Default::default()
                    };
                    let at = run_player_loop(game, 80.0, 0, 1, forward).0;
                    moved = ((at.x - 5.5).powi(2) + (at.z - 5.5).powi(2)).sqrt();
                });
                carried.push(moved);
            }
            assert!(carried[0] > 0.0, "{carried:?}");
            assert!((carried[1] / carried[0] - 3.0).abs() < 0.15, "{carried:?}");
        },
    );
}

// ------------------------------------------------------------------ potion_splash

struct SplashProbe(Arc<Mutex<Vec<(String, [f64; 3])>>>);
#[mod_api::__subscriptions]
impl Hooks for SplashProbe {
    fn potion_splash(&self, _: &mut dyn ServerHost, event: &mut mod_api::PotionSplashEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.item.to_string(), event.pos));
    }
}

/// A player throws a splash potion at the ground and an experience bottle after it: the potion
/// lands near where it was thrown and its effects apply there, the listener is told once with
/// the item and the landing point; the experience bottle (no potion) is not reported.
#[test]
#[ignore = "daily"]
fn a_thrown_splash_potion_is_reported_where_it_lands() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut left = usize::MAX;
    with_probe(SplashProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let stone = game.pack.assets.registry.default_state("minecraft:stone").unwrap();
        for x in 3..=7 {
            for z in 3..=7 {
                game.world.set(x, 63, z, stone).unwrap();
            }
        }
        game.creative = false;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(5.5, 64.0, 5.5)).unwrap());
        game.previous_position = game.player.as_ref().expect("a player").position;
        game.pitch = 90.0;
        for item in ["minecraft:splash_potion", "minecraft:experience_bottle"] {
            let mut stack = ItemStack::new(item, 1);
            if item == "minecraft:splash_potion" {
                stack = stack.with_potion("minecraft:awkward");
            }
            game.use_potion_item(&stack).unwrap();
            for _ in 0..40 {
                game.tick_projectiles_now().unwrap();
            }
        }
        left = game.creatures.projectiles.len();
    });
    assert_eq!(left, 0, "both landed");
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert_eq!(heard[0].0, "minecraft:splash_potion");
    assert!((heard[0].1[0] - 5.5).abs() < 2.0 && (heard[0].1[2] - 5.5).abs() < 2.0);
    assert!(heard[0].1[1] > 62.5 && heard[0].1[1] < 66.0, "{heard:?}");
}

// ------------------------------------------------------------------ item_despawn

struct DespawnProbe(Arc<Mutex<Vec<(String, i32)>>>);
#[mod_api::__subscriptions]
impl Hooks for DespawnProbe {
    fn item_despawn(&self, _: &mut dyn ServerHost, event: &mut mod_api::ItemDespawnEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.item.to_string(), event.count));
    }
}

/// An item entity at the end of its lifetime goes (the engine removes it) and a listener hears
/// what was lost; a young one is neither removed nor reported.
#[test]
#[ignore = "daily"]
fn an_item_reaching_its_lifetime_is_removed_and_reported() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut left = (usize::MAX, usize::MAX);
    with_probe(DespawnProbe(heard.clone()), |game| {
        creative_player(game);
        game.options.dedicated = Some(Vec::new());
        for x in -2..=2 {
            for z in -2..=2 {
                game.world
                    .chunks
                    .insert((x, z), Arc::new(horizon_client::chunk::Chunk::empty(x, z)));
            }
        }
        game.update_chunk_tickets();
        game.spawn_item(
            ItemStack::new("minecraft:stone", 3),
            [10.5, 70.0, 10.5],
            [0.0; 3],
            0,
        );
        game.spawn_item(
            ItemStack::new("minecraft:dirt", 1),
            [12.5, 70.0, 10.5],
            [0.0; 3],
            0,
        );
        game.dropped.update(0, |item| item.age = item.lifespan);
        game.ticked_entities_through = u32::MAX;
        game.tick_items();
        left = (
            game.dropped.len(),
            game.dropped
                .iter()
                .filter(|d| &*d.stack.item == "minecraft:dirt")
                .count(),
        );
    });
    assert_eq!(left, (1, 1), "only the old item went");
    assert_eq!(*heard.lock().unwrap(), [("minecraft:stone".to_string(), 3)]);
}

// ------------------------------------------------------------------ ender_entity_teleport

struct EnderProbe {
    cancel: bool,
    /// Where the listener sends each enderman's teleport, when set.
    retarget: Option<[f64; 3]>,
    heard: Arc<Mutex<Vec<u32>>>,
}
#[mod_api::__subscriptions]
impl Hooks for EnderProbe {
    fn ender_entity_teleport(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::EnderEntityTeleportEvent<'_>,
    ) -> Flow {
        self.heard.lock().unwrap().push(event.entity);
        if let Some(to) = self.retarget {
            *event.target = to;
        }
        if self.cancel {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

/// A stone floor at y 3 over the 5 by 5 chunks around (0, 0): an enderman's teleport lands on it.
fn floored_world(game: &mut Game<'_>) {
    for cx in -2..=2 {
        for cz in -2..=2 {
            game.world
                .chunks
                .insert((cx, cz), Arc::new(horizon_client::chunk::Chunk::empty(cx, cz)));
            game.block_ticks
                .add_empty_chunk(horizon_core::position::ChunkPos::new(cx, cz))
                .unwrap();
        }
    }
    let stone = game.pack.assets.registry.default_state("minecraft:stone").unwrap();
    for x in -32..48 {
        for z in -32..48 {
            game.world.set(x, 3, z, stone).unwrap();
        }
    }
}

fn enderman_at(game: &mut Game<'_>, id: u32, at: [f64; 3], seed: i64) {
    use horizon_core::random::RandomSource;
    let kind = game.res.mob_types().get("minecraft:enderman").unwrap().clone();
    let mut mob = horizon_client::mobs::Mob::new(id, kind, Vec3::new(at[0], at[1], at[2]), 0.0);
    mob.random.set_seed(seed);
    mob.persistent = true;
    game.mobs.push(mob);
}

/// The start of ring enderman `id` (ids 500 to 511), on a ring of radius 2.5 round (8.5, 8.5).
fn ring_start(id: u32) -> Vec3 {
    let angle = f64::from(id - 500) * std::f64::consts::TAU / 12.0;
    Vec3::new(8.5 + 2.5 * angle.cos(), 4.0, 8.5 + 2.5 * angle.sin())
}

/// A blast of radius 4 at (8.5, 4, 8.5) hurts a ring of 12 endermen. Returns each one's final
/// position and every enderman id the listener heard.
fn blast_the_ring(cancel: bool, retarget: Option<[f64; 3]>) -> (Vec<(u32, Vec3)>, Vec<u32>) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut ended = Vec::new();
    let probe = EnderProbe {
        cancel,
        retarget,
        heard: heard.clone(),
    };
    crate::entry::install_client_hooks();
    with_probe(probe, |game| {
        floored_world(game);
        for k in 0..12u32 {
            let at = ring_start(500 + k);
            enderman_at(game, 500 + k, [at.x, at.y, at.z], 900 + i64::from(k));
        }
        game.server_explode(
            [8.5, 4.0, 8.5],
            4.0,
            crate::game::explosion::BlockInteraction::Keep,
            false,
        )
        .unwrap();
        ended = game
            .mobs
            .iter()
            .filter(|m| m.id >= 500)
            .map(|m| (m.id, m.position))
            .collect();
    });
    let heard = heard.lock().unwrap().clone();
    (ended, heard)
}

/// How far each ring enderman went from where it started.
fn distances_moved(ended: &[(u32, Vec3)]) -> Vec<f64> {
    ended
        .iter()
        .map(|(id, at)| at.distance(ring_start(*id)))
        .collect()
}

/// `EntityTeleportEvent.EnderEntity` in `Enderman.teleport`, reached by the teleports a blast
/// causes: a mod that cancels keeps every hurt enderman where the blast left it, and without a
/// cancel the same blast moves them.
#[test]
#[ignore = "daily"]
fn a_mod_cancelling_an_endermans_teleport_keeps_it_where_the_blast_hurt_it() {
    let (cancelled, heard) = blast_the_ring(true, None);
    assert!(!heard.is_empty(), "the listener never heard a teleport");
    let moved = distances_moved(&cancelled).iter().filter(|d| **d > 3.0).count();
    assert_eq!(moved, 0, "a cancelled teleport moved an enderman");
    let (free, heard) = blast_the_ring(false, None);
    assert!(!heard.is_empty(), "the listener never heard a teleport");
    let moved = distances_moved(&free).iter().filter(|d| **d > 3.0).count();
    assert!(moved > 0, "no enderman teleported without a cancel");
}

/// A listener's `target` replaces the spot an enderman teleports to: each enderman the blast
/// sends away stands on the spot the mod named.
#[test]
#[ignore = "daily"]
fn a_mod_can_send_a_blasted_enderman_to_the_spot_it_names() {
    let spot = Vec3::new(20.5, 4.0, 20.5);
    let (ended, heard) = blast_the_ring(false, Some([spot.x, spot.y, spot.z]));
    assert!(!heard.is_empty(), "the listener never heard a teleport");
    let sent: Vec<_> = ended
        .iter()
        .filter(|(id, at)| at.distance(ring_start(*id)) > 3.0)
        .collect();
    assert!(!sent.is_empty(), "no enderman teleported");
    for (id, at) in sent {
        assert!(
            at.distance(spot) < 0.01,
            "enderman {id} stands at {at:?}, not at the named spot"
        );
    }
}

// ------------------------------------------------------------------ entity_outline

/// Runs `test` in a client game whose only mod is `hooks`.
fn with_client_probe(hooks: impl Hooks + 'static, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("coverage", Box::new(hooks))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(test)
    });
}

/// Sets the outline of every entity the client draws to `answer`.
struct OutlineProbe(Option<u32>);
#[mod_api::__subscriptions]
impl Hooks for OutlineProbe {
    fn entity_outline(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::EntityOutlineEvent<'_>,
    ) {
        *event.outline = self.0;
    }
}

/// A mod gives a plain cow an outline in its own colour (vanilla draws none for a cow that does
/// not glow); with no mod the cow has no outline.
#[test]
#[ignore = "daily"]
fn a_mod_makes_a_plain_cow_glow_in_its_own_colour() {
    let mut modded = None;
    with_client_probe(OutlineProbe(Some(0x0A_0B_0C)), |game| {
        push_mob(game, 90, "minecraft:cow", [8.5, 64.0, 8.5]);
        modded = game.mob_outline(&game.mobs[0]);
    });
    let mut plain = Some(0);
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        push_mob(game, 90, "minecraft:cow", [8.5, 64.0, 8.5]);
        plain = game.mob_outline(&game.mobs[0]);
    });
    assert_eq!(modded, Some(0x0A_0B_0C));
    assert_eq!(plain, None);
}

/// A glowing cow is outlined in white without a mod (`Entity.getTeamColor`); a mod that sets its
/// outline to nothing takes the outline away.
#[test]
#[ignore = "daily"]
fn a_mod_takes_the_outline_off_a_glowing_cow() {
    let mut vanilla = None;
    crate::game::native_entity_refs::tests::with_client_game(|game| {
        push_mob(game, 91, "minecraft:cow", [8.5, 64.0, 8.5]);
        game.mobs[0].glowing = true;
        vanilla = game.mob_outline(&game.mobs[0]);
    });
    let mut taken = Some(0);
    with_client_probe(OutlineProbe(None), |game| {
        push_mob(game, 91, "minecraft:cow", [8.5, 64.0, 8.5]);
        game.mobs[0].glowing = true;
        taken = game.mob_outline(&game.mobs[0]);
    });
    assert_eq!(vanilla, Some(0xFF_FFFF));
    assert_eq!(taken, None);
}

// ------------------------------------------------------------------ entity_portal

struct PortalEntryProbe(Arc<Mutex<Vec<(String, u32, [i32; 3])>>>);
#[mod_api::__subscriptions]
impl Hooks for PortalEntryProbe {
    fn entity_portal(&self, _: &mut dyn ServerHost, event: &mut mod_api::EntityPortalEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.dimension.to_string(), event.entity, event.pos));
    }
}

/// A zombie standing in a nether portal finishes its wait and leaves the level through it: the
/// listener hears the dimension, the zombie and the portal block it entered by. A zombie on stone
/// beside it does not leave and is not heard.
#[test]
#[ignore = "daily"]
fn a_mob_leaving_through_a_nether_portal_is_reported_with_its_portal_block() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut in_level = Vec::new();
    with_probe(PortalEntryProbe(heard.clone()), |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let stone = registry.default_state("minecraft:stone").unwrap();
        let portal = registry.default_state("minecraft:nether_portal").unwrap();
        game.world.set(8, 63, 8, stone).unwrap();
        game.world.set(8, 64, 8, portal).unwrap();
        game.world.set(8, 65, 8, portal).unwrap();
        game.world.set(12, 63, 12, stone).unwrap();
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 65.0, 8.5)).unwrap());
        game.load_ticking_neighbourhood(0, 0);
        let zombie = game.res.mob_types().get("minecraft:zombie").unwrap().clone();
        game.mobs.push(horizon_client::mobs::Mob::new(
            1,
            zombie.clone(),
            Vec3::new(8.5, 64.0, 8.5),
            0.0,
        ));
        game.mobs.push(horizon_client::mobs::Mob::new(
            2,
            zombie,
            Vec3::new(12.5, 64.0, 12.5),
            0.0,
        ));
        game.update_chunk_tickets();
        for _ in 0..3 {
            game.handle_entity_portals();
            game.find_entity_portals();
        }
        in_level = game.mobs.iter().map(|m| m.id).collect();
    });
    assert!(!in_level.contains(&1), "the zombie in the portal stayed");
    assert!(in_level.contains(&2), "the zombie on stone left");
    assert_eq!(
        *heard.lock().unwrap(),
        [("minecraft:overworld".to_string(), 1, [8, 64, 8])]
    );
}

// ------------------------------------------------------------------ entities_load

struct LoadProbe(Arc<Mutex<Vec<(String, [i32; 2], usize)>>>);
#[mod_api::__subscriptions]
impl Hooks for LoadProbe {
    fn entities_load(&self, _: &mut dyn ServerHost, event: &mut mod_api::EntitiesLoadEvent<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((event.dimension.to_string(), event.chunk, event.count));
    }
}

/// The entities saved in a chunk that finished loading join the level, and the listener hears the
/// chunk and how many came in.
#[test]
#[ignore = "daily"]
fn a_chunk_finishing_its_load_adds_its_saved_entities_and_reports_them() {
    use horizon_core::nbt::Tag;
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut kinds = Vec::new();
    with_probe(LoadProbe(heard.clone()), |game| {
        let saved = Tag::compound([
            ("id", Tag::String("minecraft:zombie".into())),
            (
                "Pos",
                Tag::List(
                    [8.5f64, 64.0, 4.5]
                        .map(|v| Tag::Double(v.to_bits()))
                        .to_vec(),
                ),
            ),
            ("UUID", Tag::IntArray(vec![91, 0, 0, 1])),
            ("PersistenceRequired", Tag::Byte(1)),
        ]);
        game.world.queue_entity_nbt((0, 0), vec![saved]);
        game.spawn_loaded_entities();
        kinds = game.mobs.iter().map(|m| m.kind.id.to_string()).collect();
    });
    assert_eq!(kinds, ["minecraft:zombie"]);
    assert_eq!(
        *heard.lock().unwrap(),
        [("minecraft:overworld".to_string(), [0, 0], 1)]
    );
}

// ------------------------------------------------------------------ block_damage_abort, entity_toggle_glide

/// A hosted world with one survival guest, `Digger` (uuid 1, connection 1), beside (0, 100, 0).
fn hosted_guest(on_ground: bool) -> Game<'static> {
    use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
    let mut game = crate::game::native_machines::tests::server_game();
    game.world
        .chunks
        .insert((0, 0), Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
    game.lan_host(
        crate::game::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            listen: false,
            announce: false,
            ..NetConfig::loopback(0, "coverage-guest".into(), 2)
        },
        HubConfig {
            default_game_mode: 0,
            guest_commands: true,
            force_game_mode: false,
            hardcore: false,
            view_distance: 2,
            simulation_distance: 2,
            dimension: "minecraft:overworld".into(),
            allow_flight: false,
            seed: 0,
            max_players: 2,
            integrated: false,
            levels: Default::default(),
            level_seeds: Default::default(),
        },
    )
    .unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::mem::forget(rx);
    let mut guest = Guest::new(
        Joined {
            conn: 1,
            uuid: 1,
            name: "Digger".into(),
            properties: Vec::new(),
            info: horizon_protocol::packets::configuration::ClientInformation::new(2),
            brand: "vanilla".into(),
            sender: PlayerSender::new(tx, Arc::default()),
            latency: Arc::new(std::sync::atomic::AtomicI32::new(0)),
            address: "127.0.0.1:25565".parse().unwrap(),
            expected: false,
        },
        1,
        [0.5, 100.0, 0.5],
        2,
    );
    guest.placed = true;
    guest.loaded = true;
    guest.dimension = "minecraft:overworld".into();
    guest.on_ground = on_ground;
    game.lan.as_mut().unwrap().hub.guests.push(guest);
    game
}

/// Runs `test` in a hosted guest world whose only mod is `hooks`.
fn with_guest_probe(
    hooks: impl Hooks + 'static,
    on_ground: bool,
    test: impl FnOnce(&mut Game<'static>),
) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("coverage", Box::new(hooks))].into();
    mod_platform::testing::with_mods(mods, || {
        let mut game = hosted_guest(on_ground);
        test(&mut game);
    });
}

struct AbortProbe(Arc<Mutex<Vec<(u128, String, [i32; 3])>>>);
#[mod_api::__subscriptions]
impl Hooks for AbortProbe {
    fn block_damage_abort(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::BlockDamageAbortEvent<'_>,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((event.player, event.name.to_string(), event.pos));
    }
}

/// `ServerPlayerGameMode.abortDestroyBlock`: a survival guest that starts digging stone and then
/// lets go leaves the stone in place, and the listener hears the guest and the block it stopped.
#[test]
#[ignore = "daily"]
fn a_guest_abandoning_a_dig_is_reported_and_the_block_stays() {
    use horizon_protocol::packets::play::{self, Serverbound as S};
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut block = None;
    with_guest_probe(AbortProbe(heard.clone()), true, |game| {
        let pos = [0, 100, 0];
        let stone = game.pack.assets.registry.default_state("minecraft:stone").unwrap();
        game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
        game.lan_guest_packet(
            1,
            S::PlayerAction(play::PlayerAction {
                action: 0,
                pos,
                direction: 1,
                sequence: 1,
            }),
        );
        game.lan_guest_packet(
            1,
            S::PlayerAction(play::PlayerAction {
                action: 2,
                pos,
                direction: 1,
                sequence: 2,
            }),
        );
        block = Some((game.world.block(pos[0], pos[1], pos[2]), stone));
    });
    let (now, stone) = block.unwrap();
    assert_eq!(now, stone, "an abandoned dig broke the block");
    assert_eq!(
        *heard.lock().unwrap(),
        [(1, "Digger".to_string(), [0, 100, 0])]
    );
}

struct GlideProbe(Arc<Mutex<Vec<(u128, String, bool)>>>);
#[mod_api::__subscriptions]
impl Hooks for GlideProbe {
    fn entity_toggle_glide(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::EntityToggleGlideEvent<'_>,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((event.player, event.name.to_string(), event.gliding));
    }
}

/// `Player.tryToStartFallFlying`: a guest in the air with an elytra worn starts gliding, and the
/// listener hears the change after it is applied. Without a glider nothing changes or is heard.
#[test]
#[ignore = "daily"]
fn a_guest_with_a_glider_on_starts_gliding_and_the_change_is_reported() {
    use horizon_protocol::packets::play::{self, Serverbound as S};
    let start = |game: &mut Game<'static>| {
        game.lan_guest_packet(
            1,
            S::PlayerCommand(play::PlayerCommand {
                id: 1,
                action: 6,
                data: 0,
            }),
        );
        game.lan.as_ref().unwrap().hub.guests[0].fall_flying
    };
    let worn = Arc::new(Mutex::new(Vec::new()));
    let mut gliding = false;
    with_guest_probe(GlideProbe(worn.clone()), false, |game| {
        game.lan.as_mut().unwrap().hub.guests.update(0, |g| {
            g.armor[1] = Some(ItemStack::new("minecraft:elytra", 1));
        });
        gliding = start(game);
    });
    assert!(gliding, "the guest with a glider did not start gliding");
    assert_eq!(*worn.lock().unwrap(), [(1, "Digger".to_string(), true)]);
    let bare = Arc::new(Mutex::new(Vec::new()));
    let mut gliding = true;
    with_guest_probe(GlideProbe(bare.clone()), false, |game| {
        gliding = start(game);
    });
    assert!(!gliding, "a guest with no glider started gliding");
    assert!(bare.lock().unwrap().is_empty());
}

// ------------------------------------------------------------------ vehicle_moved

struct VehicleMoveProbe(Arc<Mutex<Vec<(Option<u128>, String, [f64; 3], [f64; 3])>>>);
#[mod_api::__subscriptions]
impl Hooks for VehicleMoveProbe {
    fn vehicle_moved(&self, _: &mut dyn ServerHost, event: &mut mod_api::VehicleMovedEvent<'_>) {
        self.0.lock().unwrap().push((
            event.player,
            event.kind.to_string(),
            event.from,
            event.to,
        ));
    }
}

/// `VehicleMoveEvent`: a boat a guest rides is watched from the tick it is ridden. The tick after
/// the boat moves, the listener hears its kind, the rider, where it was and where the tick left it.
#[test]
#[ignore = "daily"]
fn a_guest_riding_a_boat_hears_it_move_once_a_tick() {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mut after = None;
    with_guest_probe(VehicleMoveProbe(heard.clone()), true, |game| {
        game.set_allow_commands(true);
        let stone = game.pack.assets.registry.default_state("minecraft:stone").unwrap();
        for x in 6..=11 {
            for z in 6..=11 {
                game.world.set(x, 99, z, stone).unwrap();
            }
        }
        game.block_ticks.add_empty_chunk(horizon_core::position::ChunkPos::new(0, 0)).unwrap();
        assert!(game.run_command("forceload add 0 0"));
        game.boats.push(super::boats::Boat::new(70, "oak".into(), Vec3::new(8.5, 100.0, 8.5), 0.0));
        let boat = game.boats[0].id;
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .guests
            .update(0, |g| g.vehicle = Some(boat));
        // The first tick takes the boat as the watched vehicle; nothing has moved yet.
        game.tick_world(true).unwrap();
        assert!(heard.lock().unwrap().is_empty());
        game.boats.update(0, |b| b.position.x += 1.0);
        game.tick_world(true).unwrap();
        after = Some(game.boats[0].position);
    });
    let heard = heard.lock().unwrap();
    assert_eq!(heard.len(), 1, "{heard:?}");
    let (player, kind, from, to) = &heard[0];
    assert_eq!(*player, Some(1));
    assert_eq!(kind, "minecraft:oak_boat");
    assert_eq!(*from, [8.5, 100.0, 8.5]);
    let after = after.unwrap();
    assert_eq!(*to, [after.x, after.y, after.z]);
    assert!(to[0] > from[0], "{from:?} to {to:?}");
}

// ------------------------------------------------------------------ enchant_effect

type Sparks = Arc<Mutex<Vec<(String, String, u32, u32)>>>;
struct SparkProbe(Sparks);
#[mod_api::__subscriptions]
impl Hooks for SparkProbe {
    fn data_pack_files(&self, _: &mut dyn ServerHost, event: &mut mod_api::DataPackFilesEvent<'_>) {
        let definition = serde_json::json!({
            "description":"Spark", "supported_items":"minecraft:diamond_sword", "weight":1,
            "max_level":3, "min_cost":{"base":1,"per_level_above_first":0},
            "max_cost":{"base":1,"per_level_above_first":0}, "anvil_cost":1, "slots":["mainhand"],
            "effects":{"minecraft:post_attack":[{"enchanted":"attacker","affected":"victim",
                "effect":{"type":"testmod:spark","amount":7}}]}
        });
        event.files.push((
            "enchantment/testmod:spark".into(),
            serde_json::to_vec(&definition).unwrap(),
        ));
    }
    fn enchant_effect(&self, _: &mut dyn ServerHost, event: &mut mod_api::EnchantEffectEvent<'_>) {
        assert_eq!(event.data.get("amount"), Some(&horizon_core::nbt::Tag::Byte(7)));
        self.0.lock().unwrap().push((
            event.enchantment.to_owned(),
            event.kind.to_owned(),
            event.level,
            event.victim,
        ));
    }
}

/// `EnchantmentHelper.doPostAttackEffects`: an enchantment a mod contributes as world data
/// (`data_pack_files`) with a `minecraft:post_attack` effect of its own kind, on a sword a player
/// hits a pig with, tells the listener the enchantment, kind, level and the pig's id, and the
/// hurt still lands; a sword without the enchantment tells it nothing.
#[test]
#[ignore = "daily"]
fn a_swords_data_enchantment_of_a_mod_kind_is_heard_when_it_hits_a_mob() {
    let heard: Sparks = Default::default();
    let (mut plain, mut enchanted, mut told_before) = ((0.0f32, 0.0f32), 0.0f32, 0usize);
    let mut pig_id = 0u32;
    with_probe(SparkProbe(heard.clone()), |game| {
        game.options.dedicated = Some(Vec::new());
        let root = std::env::temp_dir().join(format!("horizon-spark-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        game.world_root = root.clone();
        let stack = game.reload_datapacks(false, &[]).unwrap();
        let resources = game.options.resources.clone();
        game.world_tables = game.stage_world_tables(&stack, false, &resources).unwrap().0;
        assert!(game.stations().enchantments.get("testmod:spark").is_some());
        let mut player = PlayerMotion::new(game.motion, Vec3::new(0.0, 64.0, 0.0)).unwrap();
        player.entity_id = 7;
        player.ground.on_ground = true;
        game.player = Some(player);
        crate::game::native_entity_refs::tests::bind_local_player(game, 7, 1);
        game.lan_acting_uuid = Some(1);
        game.lan_acting_entity = Some(7);
        game.lan_acting_name = Some("attacker".into());
        let pig = game.res.mob_types().get("minecraft:pig").unwrap().clone();
        let hit = |game: &mut Game<'_>, enchanted: bool| {
            game.mobs.clear();
            game.mobs.push(horizon_client::mobs::Mob::new(
                21,
                pig.clone(),
                Vec3::new(1.0, 64.0, 0.0),
                0.0,
            ));
            let before = game.mobs[0].health;
            let mut sword = ItemStack::new("minecraft:diamond_sword", 1);
            if enchanted {
                sword.data_mut().enchantments = vec![("testmod:spark".into(), 2)];
            }
            game.inventory[game.selected] = Some(sword);
            game.attack_ticks = 100;
            game.attack_mob(0);
            (before, game.mobs[0].health)
        };
        plain = hit(game, false);
        told_before = heard.lock().unwrap().len();
        let (before, after) = hit(game, true);
        enchanted = before - after;
        pig_id = game.mobs[0].id;
        std::fs::remove_dir_all(root).unwrap();
    });
    assert!(plain.0 - plain.1 > 0.0 && enchanted > 0.0, "the sword hurt the pig");
    assert_eq!(told_before, 0, "a plain sword is not an enchant_effect");
    assert_eq!(
        *heard.lock().unwrap(),
        [("testmod:spark".to_owned(), "testmod:spark".to_owned(), 2, pig_id)]
    );
}

// ------------------------------------------------------------------ vehicle_can_jump, vehicle_riding_jump, vehicle_jump_released

type JumpLog = Arc<Mutex<Vec<(u32, i32, mod_api::RidingJumpPhase)>>>;
/// Lets oak boats jump, hears the server's riding jumps and, on the client, pushes the boat up
/// when the bar is released.
struct JumpProbe(JumpLog, Arc<Mutex<Vec<String>>>);
#[mod_api::__subscriptions]
impl Hooks for JumpProbe {
    fn vehicle_can_jump(&self, host: &dyn mod_api::Host, event: &mut mod_api::VehicleCanJumpEvent) {
        if event
            .vehicle
            .kind(host)
            .is_some_and(|kind| kind.id(host) == "minecraft:oak_boat")
        {
            event.can_jump = true;
        }
    }
    fn vehicle_riding_jump(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::VehicleRidingJumpEvent,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((event.vehicle.id(), event.power, event.phase));
    }
    fn client_packet_send(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ClientPacketSendEvent<'_>,
    ) -> Flow {
        self.1.lock().unwrap().push(event.packet.id.path().to_owned());
        Flow::Continue
    }
    fn vehicle_jump_released(
        &self,
        host: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::VehicleJumpReleasedEvent,
    ) {
        self.0
            .lock()
            .unwrap()
            .push((event.vehicle.id(), event.power, mod_api::RidingJumpPhase::Start));
        assert!(host.set_local_vehicle_velocity([0.0, 0.8, 0.0]));
    }
}

/// START_RIDING_JUMP and STOP_RIDING_JUMP from a guest riding an oak boat reach the mod with the
/// bar's power and the phase; a boat the mod does not allow, a power of zero and a passenger in
/// no vehicle tell it nothing.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_guests_riding_jump_on_an_oak_boat_only() {
    use horizon_protocol::packets::play::{self, Serverbound as S};
    let log = JumpLog::default();
    with_guest_probe(JumpProbe(log.clone(), Default::default()), true, |game| {
        let command = |game: &mut Game<'static>, action, data| {
            game.lan_guest_packet(
                1,
                S::PlayerCommand(play::PlayerCommand { id: 1, action, data }),
            );
        };
        let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
        crate::game::mods::register_iterated_registries(&root).unwrap();
        for (id, wood) in [(70, "oak"), (71, "birch")] {
            game.boats.push(super::boats::Boat::new(id, wood.into(), Vec3::new(8.5, 100.0, 8.5), 0.0));
        }
        command(game, 3, 75);
        assert!(log.lock().unwrap().is_empty(), "no vehicle");
        for (boat, expected) in [(71, 0), (70, 2)] {
            game.lan.as_mut().unwrap().hub.guests.update(0, |g| g.vehicle = Some(boat));
            command(game, 3, 0);
            command(game, 3, 75);
            command(game, 4, 0);
            assert_eq!(log.lock().unwrap().len(), expected, "boat {boat}");
        }
    });
    use mod_api::RidingJumpPhase::{Start, Stop};
    assert_eq!(*log.lock().unwrap(), [(70, 75, Start), (70, 0, Stop)]);
}

/// A client riding an oak boat it steers: the jump bar charges while jump is held, the release
/// is told to the mod (`vehicle_jump_released`), and the mod's predicted push through
/// `set_local_vehicle_velocity` lifts the boat on the next ride tick. Nothing happens on a birch
/// boat, and the setter refuses a non-finite push and a player riding nothing.
#[test]
#[ignore = "daily"]
fn a_mod_makes_a_steered_oak_boat_jump_with_a_predicted_push() {
    use horizon_client::sprint::Keys;
    use horizon_protocol::packets::play::{self, Clientbound as C};
    let log = JumpLog::default();
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(JumpProbe(log.clone(), sent.clone())),
    )]
    .into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let (client, _server) = horizon_protocol::connection::Pipe::pair();
            game.connect_local(client, "VehicleJumpTest").unwrap();
            let builtin = game.remote.as_ref().unwrap().builtin.clone();
            let kind = |name: &str| builtin.get("minecraft:entity_type").unwrap().id(name).unwrap();
            game.handle_packet(C::Login(play::Login {
                player_id: 7,
                hardcore: false,
                levels: vec!["minecraft:overworld".into()],
                max_players: 20,
                chunk_radius: 8,
                simulation_distance: 8,
                reduced_debug_info: false,
                show_death_screen: true,
                limited_crafting: false,
                spawn: play::SpawnInfo {
                    dimension_type: 0,
                    dimension: "minecraft:overworld".into(),
                    seed: 1,
                    game_type: 0,
                    previous_game_type: None,
                    debug: false,
                    flat: false,
                    last_death: None,
                    portal_cooldown: 0,
                    sea_level: 63,
                },
                online_mode: false,
                enforces_secure_chat: false,
            }))
            .unwrap();
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 70.0, 0.5)).unwrap());
            for (id, name) in [(71, "minecraft:oak_boat"), (72, "minecraft:birch_boat")] {
                game.handle_packet(C::AddEntity(play::AddEntity {
                    id,
                    uuid: u128::from(id as u32),
                    kind: kind(name),
                    position: [0.5, 70.0, 0.5],
                    velocity: [0.0; 3],
                    pitch: 0,
                    yaw: 0,
                    head_yaw: 0,
                    data: 0,
                }))
                .unwrap();
            }
            assert_eq!(game.boats.len(), 2);
            game.tickets.update(None);
            let remote = game.remote.as_mut().unwrap();
            (remote.joined, remote.first_passenger, remote.logged_in) = (true, true, true);
            remote.profile = 5;
            // The window's own ride tick, as singleplayer and a LAN host's window run it: the
            // integrated server is a separate game the window joins through memory.
            let charge = |game: &mut Game<'_>, ticks: usize| {
                for _ in 0..ticks {
                    game.remote_ride(Keys { jump: true, ..Default::default() }, 0).unwrap();
                }
                game.remote_ride(Keys::default(), 0).unwrap();
            };
            assert!(!<dyn mod_api::ClientHost>::set_local_vehicle_velocity(game, [0.0, 1.0, 0.0]));
            game.riding = Some(72);
            assert!(!game.jumpable_mount());
            charge(game, 6);
            assert!(log.lock().unwrap().is_empty() && game.mount.jump_scale == 0.0);
            game.riding = Some(71);
            // `Player.jumpableVehicle`: the jump bar is the contextual bar, and draws.
            assert!(game.jumpable_mount());
            let mut batch = horizon_client::hud::HudBatch::scratch([640, 480]);
            let empty = batch.vertices.len();
            game.draw_jump_bar(&mut batch, 320, 240);
            assert!(batch.vertices.len() > empty, "the bar of a boat");
            charge(game, 6);
            let heard = log.lock().unwrap().clone();
            assert_eq!(heard.len(), 1, "{heard:?}");
            assert_eq!(heard[0].0, 71);
            assert!((40..=60).contains(&heard[0].1), "{heard:?}");
            // The push lands on the release tick; the same tick's boat step then applies gravity.
            assert!((game.boats[0].velocity.y - 0.8).abs() < 0.1, "{}", game.boats[0].velocity.y);
            assert!(!<dyn mod_api::ClientHost>::set_local_vehicle_velocity(game, [f64::NAN, 1.0, 0.0]));
            let before = game.boats[0].position.y;
            game.remote_ride(Keys::default(), 0).unwrap();
            assert!(game.boats[0].position.y > before + 0.5, "{before} {}", game.boats[0].position.y);
            // START_RIDING_JUMP went to the server on the release, and STOP_RIDING_JUMP when the
            // bar's cooldown ended.
            let commands = |sent: &Arc<Mutex<Vec<String>>>| {
                sent.lock().unwrap().iter().filter(|p| *p == "player_command").count()
            };
            assert_eq!(commands(&sent), 1, "{:?}", sent.lock().unwrap());
            for _ in 0..10 {
                game.remote_ride(Keys::default(), 0).unwrap();
            }
            assert_eq!(commands(&sent), 2, "{:?}", sent.lock().unwrap());
            // A horse, whose jump is vanilla's own, keeps its charge from one tick to the next.
            let horse = game.res.mob_types().get("minecraft:horse").unwrap().clone();
            let mut horse = horizon_client::mobs::Mob::new(73, horse, Vec3::new(0.5, 70.0, 0.5), 0.0);
            horse.extra.set_saddled(true);
            game.mobs.push(horse);
            game.riding = Some(73);
            assert!(game.jumpable_mount());
            for _ in 0..6 {
                game.remote_ride(Keys { jump: true, ..Default::default() }, 0).unwrap();
            }
            assert_eq!(game.mount.jump_scale, 0.5);
        });
    });
}
