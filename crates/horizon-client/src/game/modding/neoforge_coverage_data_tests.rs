//! Behaviour tests for the "data and other" units of
//! `docs/design/mod-api/test-packages/data-and-other.md`: a test mod listens through the real
//! route, the engine runs its own code path, and each test asserts what the engine did with the
//! answer (a cancelled action did not happen).
use super::Game;
use crate::game::InteractTarget;
use crate::game::native_entity_refs::tests::{with_client_game, with_game};
use horizon_client::{
    items::ItemStack,
    mobs::Mob,
    chunk::Chunk,
    containers::BlockEntity,
    motion::PlayerMotion,
    signs::SignData,
};
use horizon_core::{
    geometry::Vec3,
    position::{BlockPos, ChunkPos},
};
use mod_api::{DataMap as _, Flow, Hooks, ModEntry, ServerHost};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

/// What a listener heard, and whether it cancels what it hears.
#[derive(Clone, Default)]
struct Probe {
    heard: Arc<Mutex<Vec<String>>>,
    cancel: Arc<AtomicBool>,
    /// The next server tick's `server_tick` hook schedules `(delay_ticks, token)`.
    plan: Arc<Mutex<Option<(u32, u64)>>>,
}

impl Probe {
    fn say(&self, line: impl Into<String>) -> Flow {
        self.heard.lock().unwrap().push(line.into());
        if self.cancel.load(Ordering::Relaxed) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn cancels(&self, on: bool) {
        self.cancel.store(on, Ordering::Relaxed);
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.lock().unwrap())
    }
}

struct Listener(Probe);

#[mod_api::__subscriptions]
impl Hooks for Listener {
    fn difficulty_changed(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::DifficultyChangedEvent<'_>,
    ) {
        self.0
            .say(format!("difficulty {} {}", event.from, event.to));
    }
    fn thunder_change(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::ThunderChangeEvent<'_>,
    ) -> Flow {
        self.0.say(format!("thunder {}", event.thundering))
    }
    fn tnt_primed(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::TntPrimedEvent,
    ) -> Flow {
        self.0.say(format!("tnt {:?}", event.pos))
    }
    fn leaves_decay(
        &self,
        _: &dyn mod_api::LevelHost,
        event: &mut mod_api::LeavesDecayEvent,
    ) -> Flow {
        self.0.say(format!("leaves {:?}", event.pos))
    }
    fn moisture_change(
        &self,
        _: &dyn mod_api::LevelHost,
        event: &mut mod_api::MoistureChangeEvent,
    ) -> Flow {
        self.0
            .say(format!("moisture {:?} {} {}", event.pos, event.from, event.to))
    }
    fn sponge_absorb(&self, _: &dyn mod_api::LevelHost, event: &mut mod_api::SpongeAbsorbEvent) {
        self.0.say(format!("sponge {:?}", event.pos));
    }
    fn sign_changed(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::SignChangedEvent<'_>,
    ) -> Flow {
        self.0.say(format!("sign {:?} {}", event.pos, event.lines.join("|")))
    }
    fn hanging_place(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::HangingPlaceEvent<'_>,
    ) -> Flow {
        self.0
            .say(format!("hang {} {} {:?}", event.name, event.kind, event.pos))
    }
    fn custom_click_action(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::CustomClickActionEvent<'_>,
    ) -> Flow {
        self.0
            .say(format!("click {} {} {}", event.name, event.id, event.payload.is_some()))
    }
    fn furnace_extract(&self, _: &mut dyn ServerHost, event: &mut mod_api::FurnaceExtractEvent<'_>) {
        self.0
            .say(format!("extract {} {:?} {} {}", event.name, event.pos, event.item, event.count));
    }
    fn village_siege(
        &self,
        _: &mut dyn ServerHost,
        event: &mut mod_api::VillageSiegeEvent<'_>,
    ) -> Flow {
        self.0
            .say(format!("siege {} {:?}", event.dimension, event.attempted_pos))
    }
    fn vault_loot(&self, _: &mut dyn ServerHost, event: &mut mod_api::VaultLootEvent<'_>) {
        self.0.say(format!("loot {:?} {}", event.pos, event.item));
    }
    fn sculk_bloom(&self, _: &mut dyn ServerHost, event: &mut mod_api::SculkBloomEvent<'_>) {
        self.0.say(format!("bloom {} {:?}", event.dimension, event.pos));
    }
    fn furnace_burn(&self, _: &mut dyn ServerHost, event: &mut mod_api::FurnaceBurnEvent<'_>) {
        self.0.say(format!("burn {:?} {}", event.pos, event.fuel));
    }
    fn creeper_ignite(&self, _: &mut dyn ServerHost, event: &mut mod_api::CreeperIgniteEvent<'_>) {
        self.0.say(format!("ignite {} {} {}", event.entity, event.player, event.item));
    }
    fn creeper_power(&self, _: &mut dyn ServerHost, event: &mut mod_api::CreeperPowerEvent) {
        self.0.say(format!("power {} {:?}", event.entity, event.lightning));
    }
    fn server_tick(&self, host: &mut dyn ServerHost, _: &mut mod_api::ServerTickEvent<'_>) {
        let plan = self.0.plan.lock().unwrap().take();
        if let Some((delay, token)) = plan {
            let id = host.schedule_task(delay, token).expect("a mod may schedule in its hook");
            self.0.say(format!("scheduled {}", id.0));
        }
    }
    fn scheduled_task(&self, _: &mut dyn ServerHost, event: &mut mod_api::ScheduledTaskEvent<'_>) {
        self.0
            .say(format!("task {} {} {}", event.id.0, event.owner, event.token));
    }
}

fn with_probe(test: impl FnOnce(&mut Game<'_>, &Probe)) {
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            let scratch = std::env::temp_dir().join(format!(
                "horizon-coverage-data-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            std::fs::create_dir_all(&scratch).unwrap();
            game.world_root = scratch.clone();
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 12.5)).unwrap());
            game.build_registries();
            game.set_allow_commands(true);
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            game.block_ticks
                .add_empty_chunk(ChunkPos::new(0, 0))
                .unwrap();
            test(game, probe_ref(&probe));
            std::fs::remove_dir_all(scratch).ok();
        })
    });
}

fn probe_ref(probe: &Probe) -> &Probe {
    probe
}

fn command(game: &mut Game<'_>, line: &str) {
    assert!(game.run_command(line), "{line}");
}

fn block_at(game: &Game<'_>, pos: [i32; 3]) -> String {
    let state = game.world.block(pos[0], pos[1], pos[2]);
    game.pack
        .assets
        .registry
        .state(state)
        .unwrap()
        .name
        .to_string()
}

fn random_tick(game: &mut Game<'_>, pos: BlockPos) {
    game.with_level(|b, level, ticks| b.random_tick(level, ticks, pos));
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_the_difficulty_change_and_not_a_repeat() {
    with_probe(|game, probe| {
        command(game, "difficulty hard");
        assert_eq!(game.ui.difficulty, 3);
        let heard = probe.take();
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert!(heard[0].ends_with(" hard"), "{heard:?}");
        // The same difficulty again is no change: nobody is told.
        game.run_command("difficulty hard");
        assert!(probe.take().is_empty());
        command(game, "difficulty easy");
        assert_eq!(game.ui.difficulty, 1);
        assert_eq!(probe.take(), ["difficulty hard easy"]);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_thunder_change_and_the_sky_stays_clear() {
    with_probe(|game, probe| {
        probe.cancels(true);
        command(game, "weather thunder");
        assert!(probe.take().iter().any(|line| line == "thunder true"));
        assert!(!game.world.weather.thundering, "a cancelled change keeps the old state");
        probe.cancels(false);
        command(game, "weather thunder");
        assert!(game.world.weather.thundering);
        assert!(probe.take().iter().any(|line| line == "thunder true"));
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_tnt_being_primed_by_a_redstone_signal() {
    with_probe(|game, probe| {
        command(game, "setblock 5 64 5 minecraft:tnt");
        probe.cancels(true);
        command(game, "setblock 6 64 5 minecraft:redstone_block");
        assert_eq!(probe.take(), ["tnt [5, 64, 5]"]);
        assert_eq!(block_at(game, [5, 64, 5]), "minecraft:tnt");
        assert!(game.tnts.is_empty(), "a cancelled prime lights no fuse");
        // Powered again with no cancel: the block turns into a primed entity.
        command(game, "setblock 6 64 5 minecraft:air");
        probe.cancels(false);
        command(game, "setblock 6 64 5 minecraft:redstone_block");
        assert_eq!(probe.take().len(), 1);
        assert_eq!(block_at(game, [5, 64, 5]), "minecraft:air");
        assert_eq!(game.tnts.len(), 1);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_leaves_decaying_at_distance_seven() {
    with_probe(|game, probe| {
        let leaves = "setblock 3 64 3 minecraft:oak_leaves[distance=7,persistent=false]";
        command(game, leaves);
        probe.cancels(true);
        random_tick(game, BlockPos::new(3, 64, 3));
        assert_eq!(probe.take(), ["leaves BlockPos { x: 3, y: 64, z: 3 }"]);
        assert_eq!(block_at(game, [3, 64, 3]), "minecraft:oak_leaves");
        probe.cancels(false);
        random_tick(game, BlockPos::new(3, 64, 3));
        assert_eq!(probe.take().len(), 1);
        assert_eq!(block_at(game, [3, 64, 3]), "minecraft:air");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_farmland_drying_one_step() {
    with_probe(|game, probe| {
        command(game, "setblock 4 64 4 minecraft:farmland[moisture=3]");
        let moisture = |game: &Game<'_>| {
            let state = game.world.block(4, 64, 4);
            game.pack.assets.registry.state(state).unwrap().properties["moisture"].to_string()
        };
        probe.cancels(true);
        random_tick(game, BlockPos::new(4, 64, 4));
        assert_eq!(
            probe.take(),
            ["moisture BlockPos { x: 4, y: 64, z: 4 } 3 2"]
        );
        assert_eq!(moisture(game), "3");
        probe.cancels(false);
        random_tick(game, BlockPos::new(4, 64, 4));
        assert_eq!(probe.take().len(), 1);
        assert_eq!(moisture(game), "2");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_sponge_absorb_water_and_the_sponge_turns_wet() {
    with_probe(|game, probe| {
        command(game, "setblock 3 64 3 minecraft:water");
        command(game, "setblock 4 64 3 minecraft:sponge");
        assert_eq!(probe.take(), ["sponge BlockPos { x: 4, y: 64, z: 3 }"]);
        assert_eq!(block_at(game, [4, 64, 3]), "minecraft:wet_sponge");
        assert_eq!(block_at(game, [3, 64, 3]), "minecraft:air");
        // A sponge with no water near is left dry and nobody hears.
        command(game, "setblock 12 64 3 minecraft:sponge");
        assert!(probe.take().is_empty());
        assert_eq!(block_at(game, [12, 64, 3]), "minecraft:sponge");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_task_is_due_on_the_tick_it_was_scheduled_for_and_not_before() {
    with_probe(|game, probe| {
        game.native_lifecycle.world_open_ready().unwrap();
        *probe.plan.lock().unwrap() = Some((2, 77));
        // Tick 1 schedules the task from the mod's server_tick hook: due on tick 3.
        game.native_lifecycle_server_tick_start(true);
        assert_eq!(probe.take(), ["scheduled 1"]);
        game.native_lifecycle_server_tick_start(true);
        assert!(probe.take().is_empty(), "not due on tick 2");
        game.native_lifecycle_server_tick_start(true);
        assert_eq!(probe.take(), ["task 1 coverage 77"]);
        game.native_lifecycle_server_tick_start(true);
        assert!(probe.take().is_empty(), "a task runs once");
    });
}

fn with_guest_probe(test: impl FnOnce(&mut Game<'_>, &Probe)) {
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_guest_turn_tests::with_guests(|game| test(game, &probe));
    });
}

fn sign_text(text: &str) -> horizon_protocol::packets::play::SignUpdate {
    horizon_protocol::packets::play::SignUpdate {
        pos: [2, 4, 3],
        lines: [text.into(), String::new(), String::new(), String::new()],
        front: true,
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_sign_a_guest_wrote_and_the_sign_keeps_its_text() {
    with_guest_probe(|game, probe| {
        let sign_at = || BlockEntity::Sign(SignData {
            allowed_editor: Some(12),
            ..SignData::default()
        });
        game.world.block_entities.insert((2, 4, 3), sign_at());
        let front = |game: &Game<'_>| match game.world.block_entities.get(&(2, 4, 3)) {
            Some(BlockEntity::Sign(sign)) => (sign.front.lines[0].clone(), sign.allowed_editor),
            _ => panic!("the sign is gone"),
        };
        probe.cancels(true);
        game.lan_sign_update(12, sign_text("hello"));
        assert_eq!(probe.take(), ["sign [2, 4, 3] hello|||"]);
        // A cancelled write keeps the old text and closes the editor, as vanilla does.
        assert_eq!(front(game), (String::new(), None));
        // Opened again and not cancelled: the same text goes on the sign.
        game.world.block_entities.insert((2, 4, 3), sign_at());
        probe.cancels(false);
        game.lan_sign_update(12, sign_text("hello"));
        assert_eq!(probe.take().len(), 1);
        assert_eq!(front(game).0, "hello");
    });
}

fn spawn_creeper(game: &mut Game<'_>, at: [f64; 3]) -> u32 {
    game.next_entity += 1;
    let id = game.next_entity;
    let kind = game.res.mob_types().get("minecraft:creeper").unwrap().clone();
    game.mobs
        .push(Mob::new(id, kind, Vec3::new(at[0], at[1], at[2]), 0.0));
    id
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_creeper_ignited_with_flint_and_steel() {
    with_probe(|game, probe| {
        game.screen = crate::game::Screen::Playing;
        game.selected = 0;
        let id = spawn_creeper(game, [2.5, 64.0, 2.5]);
        game.inventory[0] = Some(ItemStack::new("minecraft:flint_and_steel", 1));
        let target = InteractTarget {
            id: id as i32,
            location: [0.0, 1.0, 0.0],
        };
        assert!(game.interact_mob(Some(target)).unwrap());
        let player = horizon_client::lan::playerdata::ints_uuid(game.acting_player_uuid());
        assert_eq!(
            probe.take(),
            [format!("ignite {id} {player} minecraft:flint_and_steel")]
        );
        let creeper = game.mobs.iter().find(|m| m.id == id).unwrap();
        assert!(creeper.extra.flag, "the creeper took the spark");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_lightning_charge_a_creeper() {
    with_probe(|game, probe| {
        let id = spawn_creeper(game, [0.5, 64.0, 0.5]);
        command(game, "summon minecraft:lightning_bolt 0 64 0");
        game.tick_bolts();
        // `/summon` centres integer coordinates on the block, so the bolt is at (0.5, 64, 0.5).
        assert_eq!(probe.take(), [format!("power {id} [0.5, 64.0, 0.5]")]);
        let creeper = game.mobs.iter().find(|m| m.id == id).unwrap();
        assert!(creeper.extra.charged, "the bolt charged the creeper");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_furnace_take_fuel_and_start_burning() {
    use horizon_client::containers::{BlockEntity, Furnace, FurnaceKind};
    use std::collections::HashMap;
    with_probe(|game, probe| {
        let state = game
            .pack
            .assets
            .registry
            .default_state("minecraft:furnace")
            .unwrap();
        let pos = (8, 64, 8);
        game.world.set(pos.0, pos.1, pos.2, state).unwrap();
        let furnace = |lit_remaining| {
            BlockEntity::Furnace(Furnace {
                kind: FurnaceKind::Furnace,
                // A furnace only burns fuel while it has something to smelt.
                items: [
                    Some(ItemStack::new("minecraft:raw_iron", 1)),
                    Some(ItemStack::new("minecraft:coal", 2)),
                    None,
                ],
                lit_remaining,
                lit_total: 1600,
                cooking_timer: 0,
                cooking_total: 200,
                speed: 1.0,
                recipes_used: HashMap::new(),
            })
        };
        game.world.block_entities.insert(pos, furnace(0));
        game.tick_furnace(pos).expect("the furnace ticks");
        assert_eq!(probe.take(), ["burn [8, 64, 8] minecraft:coal"]);
        let Some(BlockEntity::Furnace(f)) = game.world.block_entities.get(&pos) else {
            panic!("no furnace");
        };
        assert!(f.lit_remaining > 0, "the coal lit it");
        assert_eq!(f.items[1].as_ref().map(|s| s.count), Some(1), "one coal burns");
        // A furnace that is already lit burns nothing new and nobody hears it.
        game.world.block_entities.insert(pos, furnace(5));
        game.tick_furnace(pos).expect("the furnace ticks");
        assert!(probe.take().is_empty(), "a lit furnace takes no fuel");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_catalyst_bloom_when_it_takes_a_mobs_experience() {
    with_probe(|game, probe| {
        command(game, "setblock 1 64 1 minecraft:sculk_catalyst");
        command(game, "summon minecraft:pig 1.5 64.0 1.5");
        command(game, "kill @e[type=minecraft:pig]");
        assert_eq!(
            probe.take(),
            [format!("bloom {} [1, 64, 1]", game.dim.id())]
        );
        assert_eq!(block_state_property(game, [1, 64, 1], "bloom"), "true");
    });
}

fn block_state_property(game: &Game<'_>, pos: [i32; 3], key: &str) -> String {
    let state = game.world.block(pos[0], pos[1], pos[2]);
    game.pack.assets.registry.state(state).unwrap().properties[key].to_string()
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_guests_custom_click_action_with_its_id_and_payload() {
    use horizon_protocol::packets::configuration::CustomClickAction;
    use horizon_protocol::packets::play::Serverbound;
    with_guest_probe(|game, probe| {
        let name = game.command_guest(12).unwrap().name.clone();
        game.lan_guest_packet(
            12,
            Serverbound::CustomClickAction(CustomClickAction {
                id: "horizon:test".into(),
                payload: None,
            }),
        );
        assert_eq!(
            probe.take(),
            [format!("click {name} horizon:test false")]
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_guest_hanging_an_item_frame_and_none_is_placed() {
    use horizon_protocol::packets::play::{self, Serverbound as S};
    with_guest_probe(|game, probe| {
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        // The frame goes on the west face of this wall, at (3, 64, 6).
        game.world
            .chunks
            .insert((0, 0), std::sync::Arc::new(horizon_client::chunk::Chunk::empty(0, 0)));
        game.world.set(4, 64, 6, stone).unwrap();
        game.lan
            .as_mut()
            .unwrap()
            .hub
            .update_guest(12, |g| {
                g.inventory[0] = Some(ItemStack::new("minecraft:item_frame", 1))
            })
            .unwrap();
        let name = game.command_guest(12).unwrap().name.clone();
        let use_frame = |game: &mut Game<'_>| {
            game.lan_guest_packet(
                12,
                S::UseItemOn(play::UseItemOn {
                    hand: 0,
                    pos: [4, 64, 6],
                    face: 4,
                    cursor: [0.5, 0.5, 0.5],
                    inside: false,
                    world_border: false,
                    sequence: 1,
                }),
            );
        };
        probe.cancels(true);
        use_frame(game);
        assert_eq!(probe.take().len(), 1, "the mod heard the placement");
        assert_eq!(game.item_frames.iter().count(), 0, "a cancelled frame is not hung");
        assert_eq!(game.command_guest(12).unwrap().name, name);
        probe.cancels(false);
        use_frame(game);
        assert_eq!(probe.take().len(), 1);
        assert_eq!(game.item_frames.iter().count(), 1, "the uncancelled frame hangs");
    });
}

/// A guest takes the output of a furnace with a click: the listener hears the guest's name, the
/// furnace, the output item and how many were taken, and the furnace's output slot is empty.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_guest_take_furnace_output_with_the_item_and_count() {
    use horizon_protocol::packets::play::{self, Serverbound as S};
    use std::collections::HashMap;
    with_guest_probe(|game, probe| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let pos = (3, 63, 5);
        let furnace_state = game
            .pack
            .assets
            .registry
            .default_state("minecraft:furnace")
            .unwrap();
        game.world.set(pos.0, pos.1, pos.2, furnace_state).unwrap();
        game.world.block_entities.insert(
            pos,
            BlockEntity::Furnace(horizon_client::containers::Furnace {
                kind: horizon_client::containers::FurnaceKind::Furnace,
                items: [None, None, Some(ItemStack::new("minecraft:iron_ingot", 3))],
                lit_remaining: 0,
                lit_total: 0,
                cooking_timer: 0,
                cooking_total: 200,
                speed: 1.0,
                recipes_used: HashMap::new(),
            }),
        );
        let name = game.command_guest(12).unwrap().name.clone();
        game.lan_guest_packet(
            12,
            S::UseItemOn(play::UseItemOn {
                hand: 0,
                pos: [pos.0, pos.1, pos.2],
                face: 1,
                cursor: [0.5, 1.0, 0.5],
                inside: false,
                world_border: false,
                sequence: 1,
            }),
        );
        let window = game
            .command_guest(12)
            .and_then(|g| g.menu.as_ref().map(|m| m.window))
            .expect("the furnace window opened");
        game.lan_guest_packet(
            12,
            S::ContainerClick(play::ContainerClick {
                container: window,
                state: 0,
                slot: 2,
                button: 0,
                input: 0,
                changed: Vec::new(),
                carried: None,
            }),
        );
        let Some(BlockEntity::Furnace(f)) = game.world.block_entities.get(&pos) else {
            panic!("no furnace");
        };
        assert!(f.items[2].is_none(), "the output slot is empty after the take");
        let carried = game.command_guest(12).and_then(|g| g.carried.clone());
        assert_eq!(carried, Some(ItemStack::new("minecraft:iron_ingot", 3)));
        assert_eq!(
            probe.take(),
            [format!("extract {name} [3, 63, 5] minecraft:iron_ingot 3")]
        );
    });
}

/// What the client listener answers: a field of view, a frame rate limit and music layers,
/// each set by the test and read by the engine on its next ask.
#[derive(Clone, Default)]
struct ClientPlan {
    fov: Arc<Mutex<Option<f32>>>,
    /// The field of view the listener answers for the hand pass.
    hand_fov: Arc<Mutex<Option<f32>>>,
    far: Arc<Mutex<Option<f32>>>,
    framerate: Arc<Mutex<Option<i32>>>,
    music: Arc<Mutex<Vec<mod_api::MusicLayer>>>,
    /// How many left clicks on empty space the listener heard.
    left: Arc<Mutex<u32>>,
    /// The player's field-of-view scale the listener answers, when set.
    modifier: Arc<Mutex<Option<f32>>>,
    /// The blink the listener answers for the health row, when set.
    blink: Arc<Mutex<Option<bool>>>,
    /// The heart rows the listener was asked for (`x_left`, `y_line_base`, `row_height`,
    /// `offset_index`, `current_health`), and the hearts it answers, when set.
    hearts_asked: Arc<Mutex<Vec<[i32; 5]>>>,
    hearts: Arc<Mutex<Option<Vec<mod_api::client::hud_layout::GuiDraw>>>>,
    /// The hands of each right click on empty space the listener heard, in order.
    right: Arc<Mutex<Vec<String>>>,
    /// The play packets the client sent that the listener saw, by their id path.
    sent: Arc<Mutex<Vec<String>>>,
    /// The panel events the listener heard, as `mod_id` and what the player did.
    panel: Arc<Mutex<Vec<String>>>,
    /// The recipe types of each recipes-received event the listener heard.
    recipes: Arc<Mutex<Vec<Vec<String>>>>,
    /// The icons the listener adds to every map it is asked about.
    decorations: Arc<Mutex<Vec<mod_api::MapDecoration>>>,
    /// Whether each map the listener was asked about was in an item frame.
    map_frames: Arc<Mutex<Vec<bool>>>,
    /// The settings the listener heard change, as `mod_id` and key.
    settings: Arc<Mutex<Vec<String>>>,
}

struct ClientListener(ClientPlan);

#[mod_api::__subscriptions]
impl Hooks for ClientListener {
    fn compute_fov(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::ComputeFovEvent) {
        let answer = if event.hand { &self.0.hand_fov } else { &self.0.fov };
        if let Some(degrees) = *answer.lock().unwrap() {
            event.degrees = degrees;
        }
    }
    fn compute_far_plane(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ComputeFarPlaneEvent,
    ) {
        if let Some(far) = *self.0.far.lock().unwrap() {
            event.far = far;
        }
    }
    fn framerate_limit(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::FramerateLimitEvent,
    ) {
        if let Some(limit) = *self.0.framerate.lock().unwrap() {
            event.limit = limit;
        }
    }
    fn left_click_empty(&self, _: &mut dyn mod_api::ClientHost, _: &mut mod_api::LeftClickEmptyEvent) {
        *self.0.left.lock().unwrap() += 1;
    }
    fn compute_fov_modifier(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ComputeFovModifierEvent<'_>,
    ) {
        if let Some(modifier) = *self.0.modifier.lock().unwrap() {
            event.modifier = modifier;
        }
    }
    fn heart_blink(&self, _: &mut dyn mod_api::ClientHost, event: &mut mod_api::HeartBlinkEvent) {
        if let Some(blink) = *self.0.blink.lock().unwrap() {
            event.blink = blink;
        }
    }
    fn health_hearts(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::HealthHeartsEvent<'_>,
    ) -> Option<Vec<mod_api::client::hud_layout::GuiDraw>> {
        self.0.hearts_asked.lock().unwrap().push([
            event.x_left,
            event.y_line_base,
            event.row_height,
            event.offset_index,
            event.current_health,
        ]);
        self.0.hearts.lock().unwrap().clone()
    }
    fn right_click_empty(&self, _: &mut dyn mod_api::ClientHost, event: &mut mod_api::RightClickEmptyEvent) {
        self.0.right.lock().unwrap().push(format!("{:?}", event.hand));
    }
    fn music_layers(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::MusicLayersEvent<'_>) {
        event.layers.extend(self.0.music.lock().unwrap().iter().cloned());
    }
    fn client_packet_send(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ClientPacketSendEvent<'_>,
    ) -> Flow {
        self.0.sent.lock().unwrap().push(event.packet.id.path().to_owned());
        Flow::Continue
    }
    fn register(&self, registrar: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        registrar
            .register_setting(mod_api::SettingSpec::toggle("auto_sort", "key.coverage.auto_sort", false))
            .unwrap();
    }
    fn setting_changed(&self, _: &mut dyn mod_api::ClientHost, event: &mut mod_api::SettingChangedEvent<'_>) {
        self.0.settings.lock().unwrap().push(format!("{} {}", event.mod_id, event.key));
    }
    fn panel_event(&self, _: &mut dyn mod_api::ClientHost, event: &mut mod_api::PanelEventEvent<'_>) {
        let what = match event.event {
            mod_api::PanelEvent::Clicked { index, right } => format!("click {index} {right}"),
            mod_api::PanelEvent::Search(text) => format!("search {text}"),
            _ => "other".to_owned(),
        };
        self.0.panel.lock().unwrap().push(format!("{} {what}", event.mod_id));
    }
    fn recipes_received(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::RecipesReceivedEvent<'_>,
    ) {
        self.0.recipes.lock().unwrap().push(event.recipe_types.to_vec());
    }
    fn map_decorations(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::MapDecorationsEvent<'_>) {
        self.0.map_frames.lock().unwrap().push(event.map.in_frame);
        event.decorations.extend(self.0.decorations.lock().unwrap().iter().cloned());
    }
}

fn with_client_plan(plan: ClientPlan, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(ClientListener(plan)),
    )]
    .into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(test)
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_sets_the_field_of_view_and_a_non_number_falls_back_to_vanilla() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        // The player's Field of View option, as the options file sets it.
        game.settings.fov = 70.0;
        // The camera's modifier eases to its target one client tick at a time.
        for _ in 0..40 {
            game.tick_fov();
        }
        let camera = [8.5, 64.0, 12.5];
        let vanilla = game.fov_degrees(1.0, camera);
        assert!(vanilla > 1.0 && vanilla < 179.0, "{vanilla}");
        *handle.fov.lock().unwrap() = Some(60.0);
        assert_eq!(game.fov_degrees(1.0, camera), 60.0);
        // A field of view that is not a number is ignored and vanilla's stands.
        *handle.fov.lock().unwrap() = Some(f32::NAN);
        assert_eq!(game.fov_degrees(1.0, camera), vanilla);
        // The hand pass: vanilla's 70 degrees (`calculateHudFov`, no fluid, alive), asked with
        // `hand` set, and answered apart from the world's.
        assert_eq!(game.hud_fov_degrees(1.0, camera), 70.0);
        *handle.hand_fov.lock().unwrap() = Some(50.0);
        assert_eq!(game.hud_fov_degrees(1.0, camera), 50.0);
        assert_eq!(game.fov_degrees(1.0, camera), vanilla);
    });
}

/// `compute_far_plane` (client): a mod widens the far plane the projection is built with; a far
/// plane that is not a number, or not past the near plane, keeps the engine's.
#[test]
#[ignore = "daily"]
fn a_mod_sets_the_far_plane_and_a_non_number_falls_back_to_the_engines() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        let engine = game.depth_far();
        assert!(engine >= 64.0, "{engine}");
        *handle.far.lock().unwrap() = Some(1_000_000.0);
        assert_eq!(game.depth_far(), 1_000_000.0);
        for bad in [f32::NAN, f32::INFINITY, 0.0, -5.0, 0.05] {
            *handle.far.lock().unwrap() = Some(bad);
            assert_eq!(game.depth_far(), engine, "a far plane of {bad}");
        }
    });
}

/// `set_fullscreen` and `fullscreen_mode` (client): the three window modes go through the
/// Fullscreen options the window applies; a splitscreen guest cannot change the shared window.
#[test]
#[ignore = "daily"]
fn a_mod_chooses_the_window_mode_through_the_fullscreen_options() {
    with_client_plan(ClientPlan::default(), |game| {
        use mod_api::{FullscreenMode::*, prelude::WindowIconClientHost as ClientHost};
        assert_eq!(ClientHost::fullscreen_mode(game), Windowed);
        for mode in [Exclusive, Borderless, Windowed, Exclusive] {
            assert!(ClientHost::set_fullscreen(game, mode));
            assert_eq!(ClientHost::fullscreen_mode(game), mode);
        }
        assert!(game.settings.fullscreen && game.settings.file.bool("exclusiveFullscreen"));
        game.options.split_guest = true;
        assert!(!ClientHost::set_fullscreen(game, Windowed));
        assert_eq!(ClientHost::fullscreen_mode(game), Exclusive);
    });
}

/// `visible_sections` (client): no world frame has been drawn, so the camera sees no sections.
#[test]
#[ignore = "daily"]
fn visible_sections_is_empty_before_a_world_frame_is_drawn() {
    with_client_plan(ClientPlan::default(), |game| {
        assert!(mod_api::prelude::ClientViewClientHost::visible_sections(game).is_empty());
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_may_lower_the_frame_rate_limit_but_never_raise_it() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        let base = game.framerate_limit();
        *handle.framerate.lock().unwrap() = Some(30);
        assert_eq!(game.framerate_limit(), base.min(30));
        *handle.framerate.lock().unwrap() = Some(10_000);
        assert_eq!(game.framerate_limit(), base, "a raise is clamped to the limit");
        // A mod answer below one is not a limit: the engine's own stands.
        *handle.framerate.lock().unwrap() = Some(0);
        assert_eq!(game.framerate_limit(), base);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_music_layer_fades_in_to_its_volume_and_out_when_it_is_dropped() {
    use horizon_client::music::MusicLayers;
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        let sound = "minecraft:music.game";
        *handle.music.lock().unwrap() = vec![mod_api::MusicLayer {
            sound: sound.into(),
            volume: 0.5,
        }];
        let playing = |game: &Game<'_>| {
            game.music_layers
                .playing()
                .map(|(s, gain)| (s.to_owned(), gain))
                .collect::<Vec<_>>()
        };
        game.tick_music();
        // One tick is one fade step from silent.
        assert_eq!(playing(game).len(), 1);
        assert_eq!(playing(game)[0].0, sound);
        assert!((playing(game)[0].1 - MusicLayers::FADE).abs() < 1.0E-6);
        for _ in 0..50 {
            game.tick_music();
        }
        assert_eq!(playing(game), [(sound.to_owned(), 0.5)]);
        // A layer the mod no longer asks for fades out and stops.
        handle.music.lock().unwrap().clear();
        for _ in 0..50 {
            game.tick_music();
        }
        assert!(playing(game).is_empty(), "{:?}", playing(game));
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_left_click_on_empty_space_and_the_miss_is_swung_as_vanilla() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        // No entity and no block in the crosshair: a miss, which vanilla swings at.
        assert!(game.pick().is_none(), "the test player aims at nothing");
        game.remote_start_attack();
        assert_eq!(*handle.left.lock().unwrap(), 1);
        assert_eq!(game.clicks.miss_time, 10, "a miss starts the miss cooldown");
    });
}

/// Villagers on a grid of homes every 16 blocks, so every spot a siege picks is in a village
/// section, with their chunks loaded.
fn village_grid(game: &mut Game<'_>) {
    let kind = game.res.mob_types().get("minecraft:villager").unwrap().clone();
    let steps: Vec<i32> = (-3..=3).map(|i| i * 16).collect();
    for cx in -4..=3 {
        for cz in -4..=3 {
            game.world
                .chunks
                .insert((cx, cz), Arc::new(Chunk::empty(cx, cz)));
        }
    }
    // A grass floor under the grid, so a zombie has ground to stand on.
    let grass = game.pack.assets.registry.default_state("minecraft:grass_block").unwrap();
    for x in -56..=56 {
        for z in -56..=56 {
            game.world.set(x, 63, z, grass).unwrap();
        }
    }
    for &x in &steps {
        for &z in &steps {
            game.next_entity += 1;
            let id = game.next_entity;
            let mut villager = Mob::new(id, kind.clone(), Vec3::new(f64::from(x) + 0.5, 64.0, f64::from(z) + 0.5), 0.0);
            villager.no_ai = true;
            villager.extra.home = Some([x, 64, z]);
            game.mobs.push(villager);
        }
    }
}

fn zombies(game: &Game<'_>) -> usize {
    game.mobs
        .iter()
        .filter(|m| m.species() == horizon_client::mobs::Species::Zombie)
        .count()
}

/// Runs one siege night: the listener answers `cancel`; returns the zombies spawned and what
/// the listener heard.
fn siege_night(cancel: bool) -> (usize, Vec<String>) {
    let mut out = (0, Vec::new());
    with_probe(|game, probe| {
        village_grid(game);
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 12.5)).unwrap());
        game.world.day_time = 18001;
        probe.cancels(cancel);
        assert!(game.arm_village_siege());
        for _ in 0..80 {
            game.tick_village_siege();
        }
        out = (zombies(game), probe.take());
    });
    out
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_village_siege_and_no_zombie_comes() {
    let (cancelled, heard) = siege_night(true);
    assert_eq!(cancelled, 0, "a cancelled siege spawns nothing");
    // The spot is asked on every tick until a siege starts, and a refusal is asked again.
    assert!(!heard.is_empty(), "the siege asked the mod");
    assert!(heard.iter().all(|l| l.starts_with("siege minecraft:overworld [")), "{heard:?}");
    let (uncancelled, _) = siege_night(false);
    assert!(uncancelled > 0, "an uncancelled siege spawns its zombies");
}

/// A vault that wakes for a player and takes a trial key ejects its loot: the listener hears
/// each item it ejects, and each one is a dropped item in the world.
#[test]
#[ignore = "daily"]
fn a_mod_hears_each_loot_item_a_vault_ejects_and_each_one_is_dropped() {
    with_probe(|game, probe| {
        game.load_server_loot();
        command(game, "setblock 5 64 5 minecraft:vault");
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(6.5, 64.0, 5.5)).unwrap());
        for _ in 0..60 {
            game.world.game_time += 1;
            game.tick_vault((5, 64, 5)).unwrap();
        }
        probe.take();
        let key = ItemStack::new("minecraft:trial_key", 1);
        assert!(game.use_vault([5, 64, 5], Some(&key)).unwrap(), "the active vault took the key");
        for _ in 0..200 {
            game.world.game_time += 1;
            game.tick_vault((5, 64, 5)).unwrap();
        }
        let heard = probe.take();
        assert!(!heard.is_empty(), "the vault ejected loot");
        assert!(heard.iter().all(|l| l.starts_with("loot [5, 64, 5] minecraft:")), "{heard:?}");
        assert_eq!(game.dropped.iter().count(), heard.len(), "every loot item is dropped in the world");
    });
}

/// A mod's player field-of-view scale reaches the camera over the next client ticks: the field of
/// view is the option's 70 degrees times the scale the camera eased to.
#[test]
#[ignore = "daily"]
fn a_mod_scales_the_player_field_of_view_and_the_camera_eases_to_it() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        game.settings.fov = 70.0;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 12.5)).unwrap());
        let camera = [8.5, 64.0, 12.5];
        let settle = |game: &mut Game<'_>| {
            for _ in 0..60 {
                game.tick_fov();
            }
            game.fov_degrees(1.0, camera)
        };
        let plain = settle(game);
        assert!((plain - 70.0).abs() < 0.5, "no mod: the option's 70 degrees, got {plain}");
        *handle.modifier.lock().unwrap() = Some(0.5);
        let scaled = settle(game);
        assert!((scaled - 35.0).abs() < 0.5, "the mod halves it: {scaled}");
    });
}

/// `heart_blink`: the mod's answer is the blink the health row draws. The HUD frame changes
/// with the answer (the blinking sprites are other pictures), and a false answer is vanilla's.
#[test]
#[ignore = "daily"]
fn a_mod_sets_the_heart_blink_and_the_health_row_draws_the_blinking_containers() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        game.set_mode_id(0);
        game.screen = crate::game::Screen::Playing;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 12.5)).unwrap());
        let frame = |game: &mut Game<'_>| {
            game.hud_layers([320, 240])
                .vertices
                .iter()
                .map(|v| (v.pos, v.uv, v.color))
                .collect::<Vec<_>>()
        };
        let vanilla = frame(game);
        *handle.blink.lock().unwrap() = Some(false);
        assert_eq!(frame(game), vanilla, "a false answer is vanilla's frame");
        *handle.blink.lock().unwrap() = Some(true);
        let blinking = frame(game);
        assert_eq!(blinking.len(), vanilla.len(), "the same sprites, blinking");
        assert_ne!(blinking, vanilla, "the mod's blink changes the health row");
    });
}

/// `health_hearts`: the mod is asked with vanilla's `extractHearts` arguments (20 health of 20
/// on a 320x240 GUI: one row at x 69, y 201, 11 px apart as `10 - (rows - 2)` gives, nothing
/// lifted), and its hearts take the place of vanilla's heart sprites.
#[test]
#[ignore = "daily"]
fn a_mod_draws_its_own_hearts_in_vanillas_heart_row() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        game.set_mode_id(0);
        game.screen = crate::game::Screen::Playing;
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 12.5)).unwrap());
        let quads = |game: &mut Game<'_>| game.hud_layers([320, 240]).vertices.len() / 4;
        let vanilla = quads(game);
        assert_eq!(
            handle.hearts_asked.lock().unwrap().last(),
            Some(&[69, 201, 11, -1, 20])
        );
        *handle.hearts.lock().unwrap() = Some(Vec::new());
        let none = quads(game);
        // At least 10 containers and 10 hearts are gone; the other rows stay.
        assert!(none <= vanilla - 20, "{none} of {vanilla}");
        *handle.hearts.lock().unwrap() = Some(vec![mod_api::client::hud_layout::GuiDraw::Sprite {
            sprite: "hud/heart/full".into(),
            x: 69,
            y: 201,
            w: 9,
            h: 9,
            region: None,
            color: u32::MAX,
            blend: mod_api::client::hud_layout::Blend::Textured,
        }]);
        assert_eq!(quads(game), none + 1, "the mod's one heart is drawn");
    });
}

/// Fuel values: a data pack file gives coal 10 and every log 5; a `/reload` gives coal 25 and
/// takes the logs away. The map is typed on items.
struct FuelMap;
impl mod_api::DataMap for FuelMap {
    type Entry = mod_api::ItemKey;
    type Value = i64;
    fn id(&self) -> &str {
        "probe:fuel"
    }
    fn decode(&self, value: &mod_api::Tag) -> Option<i64> {
        match value {
            mod_api::Tag::Int(value) => Some(i64::from(*value)),
            _ => None,
        }
    }
}

struct FuelProbe(Arc<std::sync::atomic::AtomicUsize>);
#[mod_api::__subscriptions]
impl Hooks for FuelProbe {
    fn data_map_types(&self, _: &mut dyn ServerHost, event: &mut mod_api::DataMapTypesEvent<'_>) {
        event.types.push(FuelMap.ty());
    }
    fn data_pack_files(&self, _: &mut dyn ServerHost, event: &mut mod_api::DataPackFilesEvent<'_>) {
        let load = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let file: &[u8] = if load == 1 {
            br##"{"values":{"minecraft:coal":10,"#minecraft:logs":5}}"##
        } else {
            br##"{"values":{"minecraft:coal":25},"remove":["#minecraft:logs"]}"##
        };
        event.files.push(("data_maps/probe:item/fuel".into(), file.to_vec()));
    }
}

fn fuel_request(root: &std::path::Path) -> crate::game::world_loading::WorldRequest {
    let mut request = crate::game::world_loading::WorldRequest::new(
        "test",
        Some("test"),
        Some(1),
        true,
        None,
        Arc::new(horizon_client::gamerules::RuleRegistry::vanilla()),
    )
    .unwrap();
    request.save_root = root.to_owned();
    request
}

/// `IRegistryExtension.getDataMap`: a server lists every entry a data map gives a value, in id
/// order, with the value as `data_map_value` reads it. A `/reload` replaces the values; a game
/// that is not a server answers nothing, and an unregistered map is refused.
#[test]
#[ignore = "daily"]
fn data_map_entries_list_the_server_values_in_id_order_and_a_reload_replaces_them() {
    use mod_api::{DataMapError, Tag};
    let loads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mods: mod_api::Mods = vec![ModEntry::new("fuel_probe", Box::new(FuelProbe(loads)))].into();
    mod_platform::testing::with_mods(mods, || {
        with_game(|game| {
            game.options.dedicated = Some(Vec::new());
            let root = std::env::temp_dir().join(format!("data-map-entries-{}", std::process::id()));
            game.load_world(fuel_request(&root)).unwrap();
            let values = |game: &Game<'_>| {
                game.data_map_entries("minecraft:item", "probe:fuel").unwrap()
            };
            let ids = |entries: &[(String, Tag)]| entries.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
            let first = values(game);
            assert!(first.len() > 1, "coal and the logs have values: {first:?}");
            assert!(ids(&first).windows(2).all(|w| w[0] < w[1]), "in id order");
            let value_of = |entries: &[(String, Tag)], id: &str| {
                entries.iter().find(|(e, _)| e == id).map(|(_, v)| match v {
                    Tag::Int(v) => *v,
                    _ => panic!("a fuel value is an int"),
                })
            };
            assert_eq!(value_of(&first, "minecraft:coal"), Some(10));
            assert_eq!(
                game.data_map_value("minecraft:item", "minecraft:coal", "probe:fuel").map(|v| v.is_some()),
                Ok(true),
                "the single read agrees with the list"
            );
            assert!(run_reload(game));
            let second = values(game);
            assert_eq!(ids(&second), ["minecraft:coal"], "the reload takes the logs away");
            assert_eq!(value_of(&second, "minecraft:coal"), Some(25));
            assert_eq!(
                game.data_map_entries("minecraft:item", "probe:unregistered").map(|_| ()),
                Err(DataMapError::UnknownType)
            );
            game.options.dedicated = None;
            assert_eq!(
                game.data_map_entries("minecraft:item", "probe:fuel").map(|_| ()),
                Err(DataMapError::Unavailable),
                "a game that is not a server holds no maps it may answer"
            );
            let _ = std::fs::remove_dir_all(root);
        });
    });
}

fn run_reload(game: &mut Game<'_>) -> bool {
    game.run_command("reload")
}

/// Adds one map decoration type: a treasure icon that is not drawn on a map in an item frame.
struct Treasure;
#[mod_api::__subscriptions]
impl Hooks for Treasure {
    fn map_decoration_types(
        &self,
        _: &mod_api::RegistrationContext,
        event: &mut mod_api::MapDecorationTypesEvent<'_>,
    ) {
        event.types.push(mod_api::MapDecorationType {
            id: "coverage:treasure".into(),
            sprite: "coverage:gui/treasure".into(),
            show_on_item_frame: false,
        });
    }
}

/// `map_decoration_types`: the types a mod adds are registered once at start, and each keeps
/// the sprite it draws with and whether it shows in an item frame.
#[test]
#[ignore = "daily"]
fn a_mod_map_decoration_type_is_registered_with_its_sprite_and_frame_visibility() {
    use horizon_client::map_decoration_types;
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        "game::neoforge_coverage_data_tests::a_mod_map_decoration_type_is_registered_with_its_sprite_and_frame_visibility",
        "HORIZON_DECORATION_TYPE_CHILD",
        &["game"],
    ) {
        return;
    }
    mod_platform::__private::install(vec![ModEntry::new("coverage", Box::new(Treasure))].into());
    crate::game::mods::register_map_decoration_types();
    let registered = map_decoration_types::registered();
    assert_eq!(registered.sprite("coverage:treasure"), Some("coverage:gui/treasure"));
    assert_eq!(registered.id_of("coverage:gui/treasure"), Some("coverage:treasure"));
    assert_eq!(registered.shown_on_frame("coverage:gui/treasure"), Some(false));
}

/// A mod's F3 entry: its lines come from `debug_entry_lines` and join the memory group.
struct TickCost;
#[mod_api::__subscriptions]
impl Hooks for TickCost {
    fn register_debug_entries(
        &self,
        _: &mod_api::RegistrationContext,
        event: &mut mod_api::RegisterDebugEntriesEvent<'_>,
    ) {
        event.entries.push(mod_api::DebugEntry {
            id: "coverage:tick_cost".into(),
            group: mod_api::DebugGroup::Memory,
        });
    }
    fn debug_entry_lines(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::DebugEntryLinesEvent<'_>) {
        if event.id == "coverage:tick_cost" {
            event.lines.push("tick 3ms".into());
        }
    }
}

/// `debug_entry_lines`: an enabled entry's lines are on the F3 overlay, and a disabled entry is
/// never asked and shows nothing.
#[test]
#[ignore = "daily"]
fn a_mod_debug_entry_lines_show_on_the_overlay_only_while_the_entry_is_enabled() {
    use horizon_client::{debug_entries::Status, debug_overlay::Displayer};
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        "game::neoforge_coverage_data_tests::a_mod_debug_entry_lines_show_on_the_overlay_only_while_the_entry_is_enabled",
        "HORIZON_DEBUG_ENTRY_CHILD",
        &["game"],
    ) {
        return;
    }
    mod_platform::__private::install(vec![ModEntry::new("coverage", Box::new(TickCost))].into());
    with_client_game(|game| {
        crate::game::mods::register_debug_entries(
            crate::game::execution_role::ExecutionRole::Client,
        );
        let shown = |game: &Game<'_>| {
            let mut d = Displayer::default();
            game.debug_entry_lines(&mut d, [320, 240]);
            let (left, right) = d.columns(&[]);
            left.into_iter().chain(right).collect::<Vec<_>>()
        };
        game.debug_entries
            .set_status("coverage:tick_cost", Status::AlwaysOn);
        assert!(shown(game).iter().any(|l| l == "tick 3ms"), "the mod's line is on the overlay");
        game.debug_entries.set_status("coverage:tick_cost", Status::Never);
        assert!(
            !shown(game).iter().any(|l| l == "tick 3ms"),
            "a disabled entry is not asked and shows nothing"
        );
        let host: &mut dyn mod_api::ClientHost = game;
        assert!(!host.debug_entry_shown("coverage:tick_cost"));
        assert!(host.toggle_debug_entry("coverage:tick_cost"));
        assert!(host.debug_entry_shown("coverage:tick_cost"));
        assert!(!host.toggle_debug_entry("coverage:unknown"));
        assert!(!host.debug_entry_shown("coverage:unknown"));
        assert!(shown(game).iter().any(|l| l == "tick 3ms"), "the mod switched its entry on");
        let host: &mut dyn mod_api::ClientHost = game;
        assert!(!host.toggle_debug_entry("coverage:tick_cost"));
    });
}

/// Connects the test client to a local pipe, as the client menu tests do, so its play packets
/// are sent (a client that is not connected sends nothing, and the spy hears nothing).
fn connected_client(game: &mut Game<'_>) -> horizon_protocol::connection::ConnReader {
    let (server, _writer) = crate::game::remote::tests::connect_menu_test(game);
    game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 3.5)).unwrap());
    game.set_mode_id(0);
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.offhand = None;
    server
}

/// The local player right-clicks empty space with an empty main hand and an empty off hand: the
/// listener hears each hand once, in order, and no use packet is sent for either, as vanilla's
/// `Minecraft.startUseItem` sends nothing for an empty hand.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_right_click_on_empty_space_per_empty_hand_and_no_use_is_sent() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        let _server = connected_client(game);
        game.inventory[game.selected] = None;
        assert!(game.pick().is_none(), "the test player aims at nothing");
        game.remote_use(mod_api::InteractionAttempt::Press);
        assert_eq!(*handle.right.lock().unwrap(), ["Main", "Off"]);
        let sent = handle.sent.lock().unwrap().clone();
        assert!(!sent.iter().any(|p| p == "use_item"), "an empty hand sends no use: {sent:?}");
    });
}

/// With a stick in the main hand a right click on empty space is an item use, not an empty
/// click: the listener hears no main hand, and the use packet for the stick is sent.
#[test]
#[ignore = "daily"]
fn a_held_stick_right_click_on_empty_space_is_a_use_and_not_an_empty_click() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        let _server = connected_client(game);
        game.inventory[game.selected] = Some(ItemStack::new("minecraft:stick", 1));
        game.remote_use(mod_api::InteractionAttempt::Press);
        assert!(
            !handle.right.lock().unwrap().iter().any(|h| h == "Main"),
            "a held item is not an empty main hand"
        );
        let sent = handle.sent.lock().unwrap().clone();
        assert!(sent.iter().any(|p| p == "use_item"), "the stick's use is sent: {sent:?}");
    });
}

/// A panel click and a search on the mod's own panel reach the mod as the player made them.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_panel_events_the_game_sends_for_its_panel() {
    use crate::game::native_hooks::PanelEvent;
    use crate::game::native_panel::Owner;
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        let own = Owner::Native("coverage".to_owned());
        game.panel_event(&own, PanelEvent::Clicked { index: 2, right: true });
        game.panel_event(&own, PanelEvent::Search("iron".to_owned()));
        assert_eq!(
            *handle.panel.lock().unwrap(),
            ["coverage click 2 true", "coverage search iron"]
        );
    });
}

/// The server's recipes of a type replace the window's own for the recipe helpers, the mod hears
/// the types once the last part lands, and a part with no type gives the window's own back.
#[test]
#[ignore = "daily"]
fn a_mod_hears_the_server_recipe_types_and_the_reset_gives_the_window_its_recipes_back() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        if game.player.is_none() {
            game.player = Some(PlayerMotion::new(game.motion, Vec3::new(0.5, 64.0, 0.5)).unwrap());
        }
        let own = game.recipes_of_type("minecraft:smelting").0.len();
        assert!(own > 1, "the window has its own smelting recipes: {own}");
        let types = ["minecraft:smelting".to_owned()];
        let sent = [(
            "coverage:coal_to_diamond".to_owned(),
            serde_json::json!({
                "type": "minecraft:smelting",
                "cookingtime": 100,
                "experience": 0.1,
                "ingredient": "minecraft:coal_block",
                "result": {"id": "minecraft:diamond"}
            }),
        )];
        for part in horizon_client::lan::recipes::encode_content(&types, &sent, false) {
            game.remote_recipe_content(&part);
        }
        game.recipes_received_now();
        assert_eq!(*handle.recipes.lock().unwrap(), [types.to_vec()]);
        assert!(game.synced_recipes().is_some(), "the server's recipes are in use");
        assert_eq!(game.recipes_of_type("minecraft:smelting").0.len(), 1, "the server's one recipe replaced the window's");
        for part in horizon_client::lan::recipes::encode_content(&[], &[], true) {
            game.remote_recipe_content(&part);
        }
        game.recipes_received_now();
        assert!(game.synced_recipes().is_none(), "back on the window's own recipes");
        assert_eq!(game.recipes_of_type("minecraft:smelting").0.len(), own);
        assert_eq!(handle.recipes.lock().unwrap().last(), Some(&Vec::new()));
    });
}

/// A map's icons from a mod: asked each time the map is drawn, only the rotation's low four bits
/// kept, and an icon not shown on frames left out of an item frame.
#[test]
#[ignore = "daily"]
fn a_mod_map_decoration_keeps_four_rotation_bits_and_shows_in_a_frame_only_when_allowed() {
    let plan = ClientPlan::default();
    let handle = plan.clone();
    with_client_plan(plan, |game| {
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(8.5, 64.0, 12.5)).unwrap());
        game.creative = false;
        let empty = ItemStack::new("minecraft:map", 1);
        *game.held_mut() = Some(empty.clone());
        assert!(game.use_empty_map(&empty), "an empty map is made");
        let id = game
            .held()
            .and_then(|s| s.data().and_then(|d| d.map_id))
            .expect("the held map has its id");
        let decoration = |sprite: &str, rot, shown_on_frame| mod_api::MapDecoration {
            sprite: sprite.to_owned(),
            x: 3,
            y: -4,
            rot,
            shown_on_frame,
        };
        *handle.decorations.lock().unwrap() = vec![
            decoration("coverage:gui/treasure", 18, false),
            decoration("coverage:gui/beacon", 2, true),
        ];
        let on_map = game.mod_map_decorations(id, false);
        assert_eq!(
            on_map.iter().map(|d| (d.sprite.as_str(), d.rot)).collect::<Vec<_>>(),
            [("coverage:gui/treasure", 2), ("coverage:gui/beacon", 2)]
        );
        let in_frame = game.mod_map_decorations(id, true);
        assert_eq!(
            in_frame.iter().map(|d| d.sprite.as_str()).collect::<Vec<_>>(),
            ["coverage:gui/beacon"],
            "a decoration not shown on frames is left out of an item frame"
        );
        assert_eq!(*handle.map_frames.lock().unwrap(), [false, true]);
    });
}

/// The section geometry a mod adds is kept for the mesher on a client only. The store is kept
/// once per process, so each run is a fresh one.
#[test]
#[ignore = "daily"]
fn a_mod_section_geometry_renderer_is_kept_on_the_client_and_not_on_a_server() {
    use crate::game::execution_role::ExecutionRole;
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        "game::neoforge_coverage_data_tests::a_mod_section_geometry_renderer_is_kept_on_the_client_and_not_on_a_server",
        "HORIZON_SECTION_GEOMETRY_CHILD",
        &["game"],
    ) {
        return;
    }
    struct Quads;
    impl mod_api::SectionGeometry for Quads {
        fn add(&self, _: [i32; 3], _: &mut dyn mod_api::SectionGeometryContext) {}
    }
    struct Geometry;
    #[mod_api::__subscriptions]
    impl Hooks for Geometry {
        fn add_section_geometry(
            &self,
            _: &mod_api::RegistrationContext,
            event: &mut mod_api::AddSectionGeometryEvent<'_>,
        ) {
            event.renderers.register(Arc::new(Quads));
        }
    }
    let mods: mod_api::Mods = vec![ModEntry::new("coverage", Box::new(Geometry))].into();
    mod_platform::testing::with_mods(mods, || {
        assert!(!crate::mesher::has_section_geometry());
        crate::game::mods::add_section_geometry(ExecutionRole::DedicatedServer);
        assert!(!crate::mesher::has_section_geometry(), "a server keeps no section geometry");
        crate::game::mods::add_section_geometry(ExecutionRole::Client);
        assert!(crate::mesher::has_section_geometry(), "the client keeps the mod's renderer");
    });
}

/// A game folder of this test's own, so what the game saves lands there.
fn with_scratch_game_dir(test: impl FnOnce(&mut Game<'_>, &std::path::Path)) {
    let scratch = tempfile::tempdir().unwrap();
    crate::game::options::TEST_GAME_DIR.set(Some(scratch.path().to_path_buf()));
    with_client_plan(ClientPlan::default(), |game| test(game, scratch.path()));
    crate::game::options::TEST_GAME_DIR.set(None);
}

/// A native mod's page: one key mapping (default R) as the game lists it.
fn coverage_page_row() -> horizon_mod_package::mod_list::Installed {
    use horizon_mod_package::mod_list::{Installed, KeyConflictContext, KeyMapping, NativePage};
    Installed {
        id: "coverage".into(),
        title: "Coverage 1.0".into(),
        description: String::new(),
        problem: None,
        dev: false,
        native: Some(NativePage {
            mappings: vec![KeyMapping {
                id: "sort".into(),
                label: "key.coverage.sort".into(),
                key: "key.keyboard.r".into(),
                modifiers: 0,
                context: KeyConflictContext::Gui,
                category: String::new(),
            }],
            settings: Vec::new(),
            config_screen: false,
        }),
    }
}

/// A key binding set for a mod's row is kept and saved into the game folder; an unknown key or
/// mapping is refused and saves nothing; setting the default key is the reset.
#[test]
#[ignore = "daily"]
fn a_host_key_binding_is_kept_for_the_mod_row_and_the_default_resets_it() {
    with_scratch_game_dir(|game, dir| {
        game.settings.mods.installed.push(coverage_page_row());
        let binding = |game: &Game<'_>| game.settings.mods.binding("coverage", "sort", ("key.keyboard.r", 0));
        assert!(!game.set_keybind("coverage", "sort", "not.a.key", 0), "an unknown key is refused");
        assert!(!game.set_keybind("coverage", "missing", "key.keyboard.g", 0), "an unknown mapping is refused");
        assert!(!dir.join("options.txt").exists(), "a refusal saves nothing");
        assert_eq!(binding(game), ("key.keyboard.r".to_owned(), 0));
        assert!(game.set_keybind("coverage", "sort", "key.keyboard.g", 1 | 8));
        assert_eq!(binding(game), ("key.keyboard.g".to_owned(), 1), "only shift, control and alt count");
        assert!(dir.join("options.txt").exists(), "the change is saved in the game folder");
        assert!(game.set_keybind("coverage", "sort", "key.keyboard.r", 0));
        assert_eq!(binding(game), ("key.keyboard.r".to_owned(), 0), "the default is the reset");
    });
}

/// The player changes a mod's setting on its page: the value is kept in the mod's data folder
/// as the mod registered it, then the mod hears it. A setting the mod never registered is
/// kept nowhere and heard by nobody.
#[test]
#[ignore = "daily"]
fn a_changed_setting_is_kept_in_the_mod_data_and_the_mod_hears_it_only_for_a_registered_key() {
    use horizon_mod_package::mod_list::{NativeSetting, NativeSettingValue};
    let plan = ClientPlan::default();
    let handle = plan.clone();
    let scratch = tempfile::tempdir().unwrap();
    crate::game::options::TEST_GAME_DIR.set(Some(scratch.path().to_path_buf()));
    with_client_plan(plan, |game| {
        let mut row = coverage_page_row();
        let setting = |key: &str, on| NativeSetting {
            key: key.to_owned(),
            label: "key.coverage.auto_sort".to_owned(),
            tooltip: None,
            value: NativeSettingValue::Toggle(on),
        };
        row.native.as_mut().unwrap().settings = vec![setting("auto_sort", true), setting("unregistered", true)];
        game.settings.mods.installed.clear();
        game.settings.mods.installed.push(row);
        let kept = scratch.path().join(horizon_mod_package::mod_list::DIR).join(".horizon-mod-data").join("coverage");
        game.native_setting_event(0, 1);
        assert!(!kept.join("unregistered").exists(), "an unregistered key is kept nowhere");
        assert!(handle.settings.lock().unwrap().is_empty(), "and heard by nobody");
        game.native_setting_event(0, 0);
        assert_eq!(*handle.settings.lock().unwrap(), ["coverage auto_sort"]);
        assert_eq!(std::fs::read_to_string(kept.join("auto_sort")).unwrap(), "true");
    });
    crate::game::options::TEST_GAME_DIR.set(None);
}
