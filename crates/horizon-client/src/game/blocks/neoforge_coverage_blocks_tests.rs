//! Behaviour tests for the block hooks Horizon answers from NeoForge's block events and block
//! extensions: a test mod listens through the real route, the engine runs its own code path,
//! and each test asserts what the engine did with the answer (a cancelled action did not happen).
use super::Game;
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::{chunk::Chunk, motion::PlayerMotion};
use horizon_core::{
    geometry::Vec3,
    position::{BlockPos, ChunkPos},
};
use mod_api::{BlockPart, FireOddsEvent, Flow, Hooks, LevelHost, Registrar};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

/// What a listener heard, and whether it cancels what it hears.
#[derive(Clone, Default)]
struct Probe {
    heard: Arc<Mutex<Vec<String>>>,
    cancel: Arc<AtomicBool>,
    /// Only a line starting with this is cancelled ("" for every hook).
    only: Arc<Mutex<&'static str>>,
    /// The note a note block change is rewritten to, when set.
    note: Arc<Mutex<Option<i32>>>,
}

impl Probe {
    fn say(&self, line: impl Into<String>) -> Flow {
        let line = line.into();
        let hit =
            self.cancel.load(Ordering::Relaxed) && line.starts_with(*self.only.lock().unwrap());
        self.heard.lock().unwrap().push(line);
        if hit { Flow::Cancel } else { Flow::Continue }
    }
    fn cancels(&self, on: bool) {
        *self.only.lock().unwrap() = "";
        self.cancel.store(on, Ordering::Relaxed);
    }
    fn cancels_only(&self, prefix: &'static str) {
        *self.only.lock().unwrap() = prefix;
        self.cancel.store(true, Ordering::Relaxed);
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.heard.lock().unwrap())
    }
}

/// White wool that always passes its burn roll and never lights from its neighbours.
#[derive(Clone)]
struct Tinder;
/// Stone that slows whoever walks on it.
#[derive(Clone)]
struct Mud;
#[mod_api::horizon_part]
impl BlockPart for Mud {
    fn block_speed_factor(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::BlockSpeedFactorEvent,
    ) {
        event.factor *= 0.4;
    }
}

#[mod_api::horizon_part]
impl BlockPart for Tinder {
    fn fire_odds(&self, _: &dyn LevelHost, _: &mut FireOddsEvent) -> Option<(i32, i32)> {
        Some((0, 1000))
    }
}

struct Listener(Probe);

#[mod_api::__subscriptions]
impl Hooks for Listener {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        let wool = r.block_key("minecraft:white_wool");
        r.block_part(wool, Tinder);
        let stone = r.block_key("minecraft:stone");
        r.block_part(stone, Mud);
    }
    fn bell_ring(&self, _: &dyn LevelHost, event: &mut mod_api::BellRingEvent) -> Flow {
        self.0.say(format!("bell {:?}", event.pos))
    }
    fn block_burn(&self, _: &dyn LevelHost, event: &mut mod_api::BlockBurnEvent) -> Flow {
        self.0.say(format!("burn {:?}", event.pos))
    }
    fn block_ignite(&self, _: &dyn LevelHost, event: &mut mod_api::BlockIgniteEvent) -> Flow {
        self.0
            .say(format!("ignite {:?} {}", event.pos, event.cause))
    }
    fn block_form(&self, _: &dyn LevelHost, event: &mut mod_api::BlockFormEvent) -> Flow {
        self.0.say(format!("form {:?} {:?} {:?}", event.pos, event.from, event.to))
    }
    fn block_fade(&self, _: &dyn LevelHost, event: &mut mod_api::BlockFadeEvent) -> Flow {
        self.0.say(format!("fade {:?}", event.pos))
    }
    fn block_spread(&self, _: &dyn LevelHost, event: &mut mod_api::BlockSpreadEvent) -> Flow {
        self.0.say(format!(
            "spread {} {:?} {:?}",
            event.kind, event.from, event.to
        ))
    }
    fn piston_post(&self, _: &dyn LevelHost, event: &mut mod_api::PistonPostEvent<'_>) {
        self.0.say(format!(
            "post {:?} {:?} {} {:?} {:?}",
            event.piston, event.direction, event.extending, event.push, event.destroy
        ));
    }
    fn campfire_start(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::CampfireStartEvent<'_>,
    ) {
        self.0
            .say(format!("campfire_start {:?} {}", event.pos, event.item));
    }
    fn block_cook(&self, _: &mut dyn mod_api::ServerHost, event: &mut mod_api::BlockCookEvent<'_>) {
        self.0.say(format!(
            "block_cook {:?} {} {}",
            event.pos, event.item, event.result
        ));
    }
    fn whitelist_state_update(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::WhitelistStateUpdateEvent,
    ) {
        self.0.say(format!("whitelist {}", event.enabled));
    }
    fn block_failed_dispense(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::BlockFailedDispenseEvent<'_>,
    ) {
        self.0
            .say(format!("failed_dispense {:?} {}", event.pos, event.item));
    }
    fn structure_grow(&self, _: &dyn LevelHost, event: &mut mod_api::StructureGrowEvent<'_>) {
        self.0.say(format!(
            "grow {:?} {:?}",
            event.source,
            event.placed.first()
        ));
    }
    fn left_click_block(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::LeftClickBlockEvent,
    ) -> Flow {
        self.0
            .say(format!("left_click {:?} {:?}", event.pos, event.face))
    }
    fn block_break_progress_update(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::BlockBreakProgressUpdateEvent<'_>,
    ) {
        self.0.say(format!(
            "progress {} {} {:?} {}",
            event.player, event.name, event.pos, event.progress
        ));
    }
    fn farmland_trample(
        &self,
        _: &dyn mod_api::LoopContext,
        event: &mut mod_api::FarmlandTrampleEvent,
    ) -> Flow {
        self.0.say(format!("trample {:?}", event.pos))
    }
    fn note_block_change(
        &self,
        _: &dyn LevelHost,
        event: &mut mod_api::NoteBlockChangeEvent<'_>,
    ) -> Flow {
        let flow = self.0.say(format!(
            "note {:?} {} {}",
            event.context.pos, event.context.old_note, event.new_note
        ));
        if let Some(note) = *self.0.note.lock().unwrap() {
            event.new_note = note;
        }
        flow
    }
    fn beacon_state_change(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::BeaconStateChangeEvent<'_>,
    ) {
        self.0
            .say(format!("beacon {:?} {}", event.pos, event.active));
    }
    fn vault_change_state(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::VaultChangeStateEvent<'_>,
    ) {
        self.0.say(format!("vault {:?} {}", event.pos, event.state));
    }
    fn block_lock_check(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::BlockLockCheckEvent<'_>,
    ) -> Flow {
        self.0.say(format!("lock {:?}", event.pos))
    }
    fn block_receive_game(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::BlockReceiveGameEvent<'_>,
    ) -> Flow {
        self.0
            .say(format!("receive {:?} {}", event.pos, event.event))
    }
    fn lightning_strike(
        &self,
        _: &mut dyn mod_api::ServerHost,
        event: &mut mod_api::LightningStrikeEvent,
    ) -> Flow {
        self.0
            .say(format!("strike {:?} {}", event.pos, event.cause))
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
            game.options.dedicated = Some(Vec::new());
            let scratch = std::env::temp_dir().join(format!(
                "horizon-coverage-blocks-{}-{:?}",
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
            test(game, &probe);
            std::fs::remove_dir_all(scratch).ok();
        })
    });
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

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_bell_ring_and_the_bell_stays_silent() {
    with_probe(|game, probe| {
        command(
            game,
            "setblock 4 64 5 minecraft:bell[attachment=floor,facing=east]",
        );
        game.audio.capture = Some(Vec::new());
        let rang = |game: &Game<'_>| {
            game.audio
                .capture
                .as_ref()
                .unwrap()
                .iter()
                .filter(|sound| sound.event == "minecraft:block.bell.use")
                .count()
        };
        // Power on: a cancelled ring makes no sound.
        probe.cancels(true);
        command(game, "setblock 3 64 5 minecraft:redstone_block");
        assert_eq!(probe.take(), ["bell BlockPos { x: 4, y: 64, z: 5 }"]);
        assert_eq!(rang(game), 0);
        // Power off and on again, uncancelled: the bell rings.
        command(game, "setblock 3 64 5 minecraft:air");
        probe.cancels(false);
        command(game, "setblock 3 64 5 minecraft:redstone_block");
        assert_eq!(probe.take().len(), 1);
        assert_eq!(rang(game), 1);
    });
}

/// A fire beside white wool (which always passes its burn roll), `n` ticks, each on a fresh
/// setup: how often the wool is left, became fire, or was burned away.
fn burn_trials(game: &mut Game<'_>, n: usize) -> (usize, usize, usize) {
    let registry = game.pack.assets.registry;
    let state = |name: &str| registry.default_state(name).unwrap();
    let (mut kept, mut fire, mut gone) = (0, 0, 0);
    for _ in 0..n {
        game.world
            .set(0, 63, 0, state("minecraft:netherrack"))
            .unwrap();
        game.world.set(0, 64, 0, state("minecraft:fire")).unwrap();
        game.world
            .set(1, 64, 0, state("minecraft:white_wool"))
            .unwrap();
        // Fire placed in the wool's cell needs a floor to stay.
        game.world
            .set(1, 63, 0, state("minecraft:netherrack"))
            .unwrap();
        game.with_level(|b, level, ticks| {
            level.rules.fire_spread_radius_around_player = -1;
            b.scheduled_block_tick(level, ticks, BlockPos::new(0, 64, 0));
        });
        match block_at(game, [1, 64, 0]).as_str() {
            "minecraft:white_wool" => kept += 1,
            "minecraft:fire" => fire += 1,
            _ => gone += 1,
        }
    }
    (kept, fire, gone)
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_fire_burning_a_block_away() {
    with_probe(|game, probe| {
        let (kept, fire, gone) = burn_trials(game, 60);
        assert!(
            gone > 0 && fire > 0,
            "fire burns wool away or into fire: {kept} {fire} {gone}"
        );
        probe.take();
        probe.cancels_only("burn");
        // block_burn cancels both outcomes: the wool is never touched.
        assert_eq!(burn_trials(game, 60), (60, 0, 0));
        assert!(probe.take().iter().any(|line| line.starts_with("burn ")));
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_fire_igniting_in_place_of_a_burned_block() {
    with_probe(|game, probe| {
        // Fire spread asks block_ignite for the cell it would light.
        probe.cancels_only("ignite");
        let (kept, fire, gone) = burn_trials(game, 60);
        // The cancel stops the fire only; burning the block away stays vanilla's.
        assert_eq!(fire, 0);
        assert!(kept > 0 && gone > 0, "{kept} {gone}");
        let heard = probe.take();
        assert!(
            heard.iter().any(|line| line.ends_with("spread")),
            "{heard:?}"
        );
        probe.cancels(false);
        assert!(
            burn_trials(game, 60).1 > 0,
            "uncancelled, wool becomes fire"
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_coral_block_dying() {
    with_probe(|game, probe| {
        let registry = game.pack.assets.registry;
        let alive = registry
            .default_state("minecraft:tube_coral_block")
            .unwrap();
        game.world.set(2, 64, 2, alive).unwrap();
        let tick = |game: &mut Game<'_>| {
            game.with_level(|b, level, ticks| {
                b.scheduled_block_tick(level, ticks, BlockPos::new(2, 64, 2))
            })
        };
        probe.cancels(true);
        tick(game);
        assert_eq!(block_at(game, [2, 64, 2]), "minecraft:tube_coral_block");
        assert_eq!(probe.take().len(), 1);
        probe.cancels(false);
        tick(game);
        assert_eq!(
            block_at(game, [2, 64, 2]),
            "minecraft:dead_tube_coral_block"
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_water_flowing_into_a_cell() {
    with_probe(|game, probe| {
        command(game, "fill 0 63 0 15 63 15 minecraft:stone");
        command(game, "setblock 5 64 5 minecraft:water");
        let flow = |game: &mut Game<'_>| {
            game.with_level(|b, level, ticks| {
                b.scheduled_fluid_tick(level, ticks, BlockPos::new(5, 64, 5))
            })
        };
        probe.cancels(true);
        flow(game);
        assert_eq!(block_at(game, [6, 64, 5]), "minecraft:air");
        let heard = probe.take();
        assert!(
            heard.iter().any(|line| line.starts_with("spread fluid")),
            "{heard:?}"
        );
        probe.cancels(false);
        flow(game);
        assert_eq!(block_at(game, [6, 64, 5]), "minecraft:water");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_lightning_bolt() {
    with_probe(|game, probe| {
        probe.cancels(true);
        // The cancelled summon fails, as vanilla's does when the entity can't be added.
        assert!(!game.run_command("summon minecraft:lightning_bolt 3 64 3"));
        assert!(game.bolts.is_empty(), "a cancelled strike makes no bolt");
        assert!(probe.take()[0].ends_with("command"));
        probe.cancels(false);
        command(game, "summon minecraft:lightning_bolt 3 64 3");
        assert_eq!(game.bolts.len(), 1);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_the_piston_after_it_pushed_a_block() {
    use horizon_core::geometry::Direction;
    with_probe(|game, probe| {
        let registry = game.pack.assets.registry;
        let state = |name: &str| registry.default_state(name).unwrap();
        let mut piston = registry.state(state("minecraft:piston")).cloned().unwrap();
        piston.properties.insert("facing".into(), "east".into());
        let piston = registry.resolve(&piston).unwrap();
        game.world.set(10, 64, 12, piston).unwrap();
        game.world
            .set(9, 64, 12, state("minecraft:redstone_block"))
            .unwrap();
        game.world
            .set(11, 64, 12, state("minecraft:stone"))
            .unwrap();
        game.with_level(|b, level, ticks| {
            b.client_block_event(
                level,
                ticks,
                BlockPos::new(10, 64, 12),
                0,
                Direction::East as i32,
            )
        });
        // The block is moving, and the mod heard the finished push: which piston, which way,
        // and the block it pushed.
        assert!(!game.block_ticks.moving_pistons.is_empty());
        assert_eq!(
            probe.take(),
            [
                "post BlockPos { x: 10, y: 64, z: 12 } [1, 0, 0] true [BlockPos { x: 11, y: 64, z: 12 }] []"
            ]
        );
    });
}

/// A lit campfire with a block entity, and a porkchop in the hand.
fn campfire_and_porkchop(game: &mut Game<'_>) -> (i32, i32, i32) {
    command(game, "gamemode survival");
    command(game, "setblock 5 64 5 minecraft:campfire[lit=true]");
    let key = (5, 64, 5);
    game.world.block_entities.insert(
        key,
        horizon_client::containers::BlockEntity::Campfire(Box::default()),
    );
    *game.held_mut() = Some(horizon_client::items::ItemStack::new(
        "minecraft:porkchop",
        2,
    ));
    key
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_food_start_cooking_on_a_campfire() {
    with_probe(|game, probe| {
        let key = campfire_and_porkchop(game);
        assert_eq!(game.use_on_campfire([5, 64, 5]).unwrap(), Some(true));
        // The food is on the fire and the hand gave one up.
        let Some(horizon_client::containers::BlockEntity::Campfire(fire)) =
            game.world.block_entities.get(&key)
        else {
            panic!("the campfire lost its block entity");
        };
        assert_eq!(
            fire.items[0].as_ref().unwrap().item.as_ref(),
            "minecraft:porkchop"
        );
        assert_eq!(game.held().unwrap().count, 1);
        assert_eq!(
            probe.take(),
            ["campfire_start [5, 64, 5] minecraft:porkchop"]
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_campfire_finish_cooking() {
    with_probe(|game, probe| {
        let key = campfire_and_porkchop(game);
        assert_eq!(game.use_on_campfire([5, 64, 5]).unwrap(), Some(true));
        probe.take();
        // One tick short of done.
        if let Some(horizon_client::containers::BlockEntity::Campfire(fire)) =
            game.world.block_entities.get_mut(&key)
        {
            fire.progress[0] = fire.total[0] - 1;
        }
        game.dropped.clear();
        game.tick_campfire(key).unwrap();
        assert_eq!(
            probe.take(),
            ["block_cook [5, 64, 5] minecraft:porkchop minecraft:cooked_porkchop"]
        );
        // The engine dropped the very result the mod was told.
        assert!(
            game.dropped
                .iter()
                .any(|d| &*d.stack.item == "minecraft:cooked_porkchop")
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_the_whitelist_change_only_when_it_changes() {
    use horizon_client::server::user_lists::{BanList, IpBanList, OpList, WhiteList};
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        let mut game = crate::game::native_machines::tests::server_game();
        let dir =
            std::env::temp_dir().join(format!("horizon-coverage-white-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lists = Arc::new(Mutex::new(crate::game::dedicated::Lists {
            ops: OpList::new(dir.join("ops.json")),
            white: WhiteList::new(dir.join("whitelist.json")),
            bans: BanList::new(dir.join("banned-players.json")),
            ip_bans: IpBanList::new(dir.join("banned-ips.json")),
            use_whitelist: false,
            enforce_whitelist: false,
            op_level: 4,
            player_idle_timeout: 0,
            stop: false,
            autosave: true,
            whitelist_bypass: Vec::new(),
        }));
        game.set_using_whitelist(&lists, true);
        assert!(lists.lock().unwrap().use_whitelist);
        assert_eq!(probe.take(), ["whitelist true"]);
        // Already on: nothing changed, nothing heard.
        game.set_using_whitelist(&lists, true);
        assert!(probe.take().is_empty());
        game.set_using_whitelist(&lists, false);
        assert!(!lists.lock().unwrap().use_whitelist);
        assert_eq!(probe.take(), ["whitelist false"]);
        std::fs::remove_dir_all(dir).ok();
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_dispenser_fail_and_the_item_stays() {
    use horizon_core::geometry::Direction;
    with_probe(|game, probe| {
        let registry = game.pack.assets.registry;
        let state = |name: &str| registry.default_state(name).unwrap();
        let flint = || horizon_client::items::ItemStack::new("minecraft:flint_and_steel", 1);
        // Flint and steel against stone has nothing to light: the dispense fails.
        game.world.set(4, 64, 3, state("minecraft:stone")).unwrap();
        let left = game
            .dispense_item((3, 64, 3), Direction::East, flint())
            .unwrap();
        assert_eq!(left.map(|s| s.count), Some(1));
        assert_eq!(block_at(game, [4, 64, 3]), "minecraft:stone");
        assert_eq!(
            probe.take(),
            ["failed_dispense [3, 64, 3] minecraft:flint_and_steel"]
        );
        // Against a free cell over stone it lights a fire, and nothing fails.
        game.world.set(4, 64, 3, state("minecraft:air")).unwrap();
        game.world.set(4, 63, 3, state("minecraft:stone")).unwrap();
        game.dispense_item((3, 64, 3), Direction::East, flint())
            .unwrap();
        assert_eq!(block_at(game, [4, 64, 3]), "minecraft:fire");
        // The only thing the mod hears is the ignition itself.
        assert_eq!(
            probe.take(),
            ["ignite BlockPos { x: 4, y: 64, z: 3 } flint_and_steel"]
        );
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_tree_grow_with_the_blocks_it_placed() {
    with_probe(|game, probe| {
        super::growth::install_live_features(
            &game.res,
            &game.pack,
            &game.options,
            &Default::default(),
        );
        // `PlaceCommand.checkLoaded`: the 3x3 chunks around the position.
        for cx in -1..=1 {
            for cz in -1..=1 {
                if !game.world.chunks.contains_key(&(cx, cz)) {
                    game.world
                        .chunks
                        .insert((cx, cz), Arc::new(Chunk::empty(cx, cz)));
                }
                let _ = game.block_ticks.add_empty_chunk(ChunkPos::new(cx, cz));
            }
        }
        command(game, "setblock 5 63 5 minecraft:dirt");
        command(game, "place feature minecraft:oak 5 64 5");
        let heard = probe.take();
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert!(
            heard[0].starts_with("grow BlockPos { x: 5, y: 64, z: 5 } "),
            "{heard:?}"
        );
        // The tree stands where the mod was told it was placed.
        assert_eq!(block_at(game, [5, 64, 5]), "minecraft:oak_log");
    });
}

/// A hosted world with one survival guest standing beside (0, 100, 0).
fn hosted_digger() -> Game<'static> {
    use horizon_client::lan::{Joined, NetConfig, PlayerSender, guest::Guest, hub::HubConfig};
    let mut game = crate::game::native_machines::tests::server_game();
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    game.lan_host(
        crate::game::lan::LanSettings {
            port: 0,
            guest_commands: true,
            force_game_mode: false,
        },
        NetConfig {
            listen: false,
            announce: false,
            ..NetConfig::loopback(0, "coverage-dig".into(), 2)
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
    guest.on_ground = true;
    game.lan.as_mut().unwrap().hub.guests.push(guest);
    game
}

fn start_dig(game: &mut Game<'_>, pos: [i32; 3]) {
    use horizon_protocol::packets::play::{self, Serverbound as S};
    game.lan_guest_packet(
        1,
        S::PlayerAction(play::PlayerAction {
            action: 0,
            pos,
            direction: 1,
            sequence: 1,
        }),
    );
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_guests_left_click_and_the_block_stays() {
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        let mut game = hosted_digger();
        let pos = [0, 100, 0];
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        // Creative: a click breaks the block at once, unless a mod cancels it.
        game.lan.as_mut().unwrap().hub.guests.update(0, |g| {
            g.game_mode = 1;
            g.abilities.update_for_mode(1);
        });
        game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
        probe.cancels(true);
        start_dig(&mut game, pos);
        assert_eq!(game.world.block(pos[0], pos[1], pos[2]), stone);
        assert_eq!(probe.take(), ["left_click [0, 100, 0] [0, 1, 0]"]);
        probe.cancels(false);
        start_dig(&mut game, pos);
        assert_ne!(game.world.block(pos[0], pos[1], pos[2]), stone);
        assert_eq!(probe.take().len(), 1);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_guests_dig_progress_in_the_stages_its_crack_shows() {
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        let mut game = hosted_digger();
        let pos = [0, 100, 0];
        let stone = game
            .pack
            .assets
            .registry
            .default_state("minecraft:stone")
            .unwrap();
        game.world.set(pos[0], pos[1], pos[2], stone).unwrap();
        game.lan.as_mut().unwrap().hub.ticks = 100;
        start_dig(&mut game, pos);
        for tick in 101..=103 {
            game.lan.as_mut().unwrap().hub.ticks = tick;
            game.lan.as_mut().unwrap().hub.guests.update(0, |g| {
                g.inventory[0] = (tick != 102)
                    .then(|| horizon_client::items::ItemStack::new("minecraft:diamond_pickaxe", 1))
            });
            game.as_guest(1, |g| {
                g.forced_hit = Some(crate::game::hit::Hit {
                    inside: false,
                    pos,
                    face: [0, 1, 0],
                    point: [0.5, 100.5, 0.5],
                });
                g.tick_mining().unwrap();
                g.forced_hit = None;
            });
            game.guest_dig_feedback(1);
        }
        // The same stages the crack packets carry (stone: pickaxe 8/1.5/30, hand 1/1.5/100).
        assert_eq!(
            probe.take(),
            [
                "left_click [0, 100, 0] [0, 1, 0]",
                "progress 1 Digger [0, 100, 0] 0",
                "progress 1 Digger [0, 100, 0] 3",
                "progress 1 Digger [0, 100, 0] 0",
                "progress 1 Digger [0, 100, 0] 7"
            ]
        );
    });
}

/// Runs `body` in a fresh process with the listener installed through the client library's
/// hooks as well (the movement loop asks the mods through them).
fn isolated(name: &str, body: impl FnOnce(&mut Game<'_>, &Probe)) {
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        &format!("game::neoforge_coverage_blocks_tests::{name}"),
        "HORIZON_COVERAGE_BLOCKS_CHILD",
        &["valid"],
    ) {
        return;
    }
    crate::entry::install_client_hooks();
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    mod_platform::__private::install(mods.clone());
    crate::game::api_values::install_parts(&mods).unwrap();
    with_game(|game| body(game, &probe));
}

/// The player simulated for `ticks` through the movement loop, where it ends.
fn simulate(
    game: &mut Game<'_>,
    from: Vec3,
    keys: horizon_client::sprint::Keys,
    ticks: usize,
) -> Vec3 {
    let mut player = PlayerMotion::new(game.motion, from).unwrap();
    player.entity_id = 3;
    player.ground.on_ground = true;
    let mut world = horizon_client::motion::MotionWorld {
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
    for _ in 0..ticks {
        world.controlled_simulation_tick(keys).unwrap();
    }
    world.player.position
}

#[test]
#[ignore = "daily"]
fn a_block_part_slows_a_player_walking_on_its_block() {
    isolated(
        "a_block_part_slows_a_player_walking_on_its_block",
        |game, _| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let walk = |game: &mut Game<'_>, floor: &str| {
                let state = registry.default_state(floor).unwrap();
                for z in 0..16 {
                    game.world.set(5, 63, z, state).unwrap();
                }
                let keys = horizon_client::sprint::Keys {
                    forward: true,
                    ..Default::default()
                };
                let from = Vec3::new(5.5, 64.0, 0.5);
                let end = simulate(game, from, keys, 12);
                ((end.x - from.x).powi(2) + (end.z - from.z).powi(2)).sqrt()
            };
            // The part halves the block's speed factor; glass keeps vanilla's.
            let glass = walk(game, "minecraft:glass");
            let stone = walk(game, "minecraft:stone");
            assert!(glass > 0.5, "{glass}");
            assert!(stone < glass * 0.7, "stone {stone}, glass {glass}");
        },
    );
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_player_trampling_farmland() {
    isolated(
        "a_mod_cancels_a_player_trampling_farmland",
        |game, probe| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let registry = game.pack.assets.registry;
            let farmland = registry.default_state("minecraft:farmland").unwrap();
            let land = |game: &mut Game<'_>| {
                game.world.set(5, 64, 5, farmland).unwrap();
                let mut player = PlayerMotion::new(game.motion, Vec3::new(5.5, 65.2, 5.5)).unwrap();
                player.entity_id = 3;
                player.fall_distance = 8.0;
                player.velocity.y = -0.5;
                let mut world = horizon_client::motion::MotionWorld {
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
                for _ in 0..10 {
                    world
                        .controlled_simulation_tick(horizon_client::sprint::Keys::default())
                        .unwrap();
                }
                block_at(game, [5, 64, 5])
            };
            probe.cancels_only("trample");
            assert_eq!(land(game), "minecraft:farmland");
            assert!(!probe.take().is_empty(), "the mod was asked");
            probe.cancels(false);
            assert_eq!(land(game), "minecraft:dirt");
        },
    );
}

#[test]
#[ignore = "daily"]
fn a_mod_rewrites_and_cancels_a_players_note_block_tuning() {
    with_probe(|game, probe| {
        command(game, "setblock 5 64 5 minecraft:note_block");
        let hit = crate::game::hit::Hit {
            inside: false,
            pos: [5, 64, 5],
            face: [0, 1, 0],
            point: [5.5, 65.0, 5.5],
        };
        let note = |game: &Game<'_>| {
            let state = game.world.block(5, 64, 5);
            game.pack.assets.registry.state(state).unwrap().properties["note"].clone()
        };
        // Vanilla cycles the note by one.
        game.use_hand(Some(&hit)).unwrap();
        assert_eq!(note(game), "1");
        assert_eq!(probe.take().len(), 1);
        // The mod picks the note.
        *probe.note.lock().unwrap() = Some(7);
        game.use_hand(Some(&hit)).unwrap();
        assert_eq!(note(game), "7");
        // The mod cancels: the note stays.
        *probe.note.lock().unwrap() = None;
        probe.take();
        probe.cancels(true);
        game.use_hand(Some(&hit)).unwrap();
        assert_eq!(note(game), "7");
        assert_eq!(probe.take().len(), 1);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_beacon_turn_on_and_off() {
    with_probe(|game, probe| {
        command(game, "fill 7 63 7 9 63 9 minecraft:iron_block");
        command(game, "setblock 8 64 8 minecraft:beacon");
        let key = (8, 64, 8);
        game.world.block_entities.insert(
            key,
            horizon_client::containers::BlockEntity::Beacon(Box::default()),
        );
        let levels = |game: &Game<'_>| match game.world.block_entities.get(&key) {
            Some(horizon_client::containers::BlockEntity::Beacon(b)) => b.levels,
            _ => panic!("no beacon"),
        };
        // A check of the beam, then the pyramid is counted on a multiple of 80 ticks.
        game.world.game_time = 80;
        for _ in 0..3 {
            game.tick_beacon_at(key);
        }
        assert_eq!(levels(game), 1);
        assert_eq!(probe.take(), ["beacon [8, 64, 8] true"]);
        command(game, "fill 7 63 7 9 63 9 minecraft:air");
        for _ in 0..3 {
            game.tick_beacon_at(key);
        }
        assert_eq!(levels(game), 0);
        assert_eq!(probe.take(), ["beacon [8, 64, 8] false"]);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_locks_a_container_against_a_guest() {
    let probe = Probe::default();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "coverage",
        Box::new(Listener(probe.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        let mut game = hosted_digger();
        game.options.dedicated = Some(Vec::new());
        let level = game.level("minecraft:overworld").unwrap();
        let chest = game
            .pack
            .assets
            .registry
            .default_state("minecraft:chest")
            .unwrap();
        game.level_set_block(
            level,
            [0, 64, 0],
            chest,
            mod_api::BlockUpdateFlags::NEIGHBORS,
        )
        .unwrap();
        game.world.block_entities.insert(
            (0, 64, 0),
            horizon_client::containers::BlockEntity::Chest(vec![None; 27]),
        );
        assert_eq!(
            game.open_block_menu(1, (0, 64, 0)),
            crate::game::lan_actions::MenuOpen::Opened
        );
        game.guest_close_all(1);
        probe.take();
        probe.cancels(true);
        assert_eq!(
            game.open_block_menu(1, (0, 64, 0)),
            crate::game::lan_actions::MenuOpen::Refused
        );
        assert_eq!(probe.take(), ["lock [0, 64, 0]"]);
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_cancels_a_sculk_sensor_hearing_a_vibration() {
    with_probe(|game, probe| {
        // The setup of `vibration_source_tests`: the sensor joins the level's own index, and a
        // hurt pig is the vibration.
        // A sensor receives only where the chunks around it tick too.
        for cx in -1..=1 {
            for cz in -1..=1 {
                if !game.world.chunks.contains_key(&(cx, cz)) {
                    game.world
                        .chunks
                        .insert((cx, cz), Arc::new(Chunk::empty(cx, cz)));
                    game.block_ticks
                        .add_empty_chunk(ChunkPos::new(cx, cz))
                        .unwrap();
                }
            }
        }
        game.sculk_prepare();
        command(game, "fill 0 99 0 15 99 15 stone");
        command(game, "setblock 8 100 8 sculk_sensor");
        game.sculk_sync_index();
        command(
            game,
            "summon pig 5.5 100 8.5 {NoAI:1b,NoGravity:1b,PersistenceRequired:1b,Health:10f,UUID:[I;100,0,0,1]}",
        );
        let phase = |game: &Game<'_>| {
            let state = game.world.block(8, 100, 8);
            game.pack.assets.registry.state(state).unwrap().properties["sculk_sensor_phase"].clone()
        };
        assert_eq!(phase(game), "inactive");
        // A second pig, as a pig just hurt is invulnerable for a while.
        command(
            game,
            "summon pig 5.5 100 9.5 {NoAI:1b,NoGravity:1b,PersistenceRequired:1b,Health:10f,UUID:[I;100,0,0,2]}",
        );
        let shake = |game: &mut Game<'_>, pig: u8| {
            command(
                game,
                &format!("damage 00000064-0000-0000-0000-00000000000{pig} 1"),
            );
            for _ in 0..40 {
                game.world.game_time += 1;
                // A sensor ticks in a lit chunk the player's tickets keep ticking.
                for cx in -1..=1 {
                    for cz in -1..=1 {
                        Arc::make_mut(game.world.chunks.get_mut(&(cx, cz)).unwrap()).lit = true;
                    }
                }
                game.update_chunk_tickets();
                game.tick_sculk_entities();
                game.tick_sculk_blocks().unwrap();
            }
        };
        probe.cancels(true);
        shake(game, 1);
        assert!(!probe.take().is_empty(), "the mod was told");
        assert_eq!(phase(game), "inactive");
        probe.cancels(false);
        shake(game, 2);
        assert!(probe.take().iter().any(|line| line.starts_with("receive")));
        assert_eq!(phase(game), "active");
    });
}

#[test]
#[ignore = "daily"]
fn a_mod_hears_a_vault_wake_when_a_player_comes_near() {
    with_probe(|game, probe| {
        command(game, "setblock 5 64 5 minecraft:vault");
        // The player stands beside the vault.
        game.player = Some(PlayerMotion::new(game.motion, Vec3::new(6.5, 64.0, 5.5)).unwrap());
        let state = |game: &Game<'_>| {
            let state = game.world.block(5, 64, 5);
            game.pack.assets.registry.state(state).unwrap().properties["vault_state"].clone()
        };
        assert_eq!(state(game), "inactive");
        for _ in 0..60 {
            game.world.game_time += 1;
            game.tick_vault((5, 64, 5)).unwrap();
        }
        assert_eq!(state(game), "active");
        assert_eq!(probe.take(), ["vault [5, 64, 5] active"]);
    });
}

/// Lets whoever walks through stone: a code declaration of a vanilla block's collision.
struct Ghost;

#[mod_api::__subscriptions]
impl Hooks for Ghost {
    fn vanilla_block_shapes(
        &self,
        _: &mod_api::RegistrationContext,
        event: &mut mod_api::VanillaBlockShapesEvent<'_>,
    ) {
        let mut shapes = mod_api::VanillaBlockShapes::new(["minecraft:stone"]);
        shapes.collision_context_shapes.insert(
            mod_api::ShapeEntityKind::Player,
            mod_api::VanillaShape::Table(mod_api::BlockShapes {
                properties: Vec::new(),
                values: Default::default(),
                default: Some(Vec::new()),
            }),
        );
        event.shapes.push(shapes);
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_declares_a_vanilla_blocks_collision_in_code_and_a_player_walks_through_it() {
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        "game::neoforge_coverage_blocks_tests::a_mod_declares_a_vanilla_blocks_collision_in_code_and_a_player_walks_through_it",
        "HORIZON_COVERAGE_SHAPES_CHILD",
        &["valid"],
    ) {
        return;
    }
    crate::entry::install_client_hooks();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("ghost", Box::new(Ghost))].into();
    mod_platform::__private::install(mods.clone());
    crate::game::api_values::install_parts(&mods).unwrap();
    let base = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let root = crate::game::mods::content_root(&base, &Default::default())
        .unwrap()
        .prepared()
        .to_path_buf();
    crate::game::native_entity_refs::tests::with_game_at(root, |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        // A wall of stone at x 5 and one of glass at x 8, two blocks high, at z 3.
        for (x, block) in [(5, "minecraft:stone"), (8, "minecraft:glass")] {
            let state = registry.default_state(block).unwrap();
            for y in 64..=65 {
                game.world.set(x, y, 3, state).unwrap();
            }
            for z in 0..10 {
                game.world
                    .set(x, 63, z, registry.default_state("minecraft:dirt").unwrap())
                    .unwrap();
            }
        }
        let keys = horizon_client::sprint::Keys {
            forward: true,
            ..Default::default()
        };
        let through = simulate(game, Vec3::new(5.5, 64.0, 0.5), keys, 40);
        let blocked = simulate(game, Vec3::new(8.5, 64.0, 0.5), keys, 40);
        assert!(
            through.z > 4.0,
            "the declared stone lets the player pass: {through:?}"
        );
        assert!(blocked.z < 3.0, "glass still stops the player: {blocked:?}");
    });
}

/// Grass that always reads as snowy, a poppy that may stand on any ground and a dandelion that
/// survives on any ground: the parts the shape, survival and ground tests below place.
#[derive(Clone)]
struct Snowy;
#[derive(Clone)]
struct Standing;
#[derive(Clone)]
struct Rooted;

#[mod_api::horizon_part]
impl BlockPart for Snowy {
    fn update_shape(
        &self,
        level: &mut dyn mod_api::LevelTicksHost,
        event: &mut mod_api::UpdateShapeEvent,
    ) -> Option<mod_api::BlockState> {
        level.state_with_property(event.state, "snowy", "true")
    }
}

#[mod_api::horizon_part]
impl BlockPart for Standing {
    fn may_place_on(
        &self,
        _: &dyn LevelHost,
        _: &mut mod_api::MayPlaceOnEvent,
    ) -> Option<bool> {
        Some(true)
    }
}

#[mod_api::horizon_part]
impl BlockPart for Rooted {
    fn can_survive(&self, _: &dyn LevelHost, _: &mut mod_api::CanSurviveEvent) -> Option<bool> {
        Some(true)
    }
}

/// Stone that reads as a comparator source of 9, and gold that gives a redstone signal.
#[derive(Clone)]
struct Gauge;
#[derive(Clone)]
struct Source;

#[mod_api::horizon_part]
impl BlockPart for Gauge {
    fn has_analog_output(&self, _: &dyn LevelHost, event: &mut mod_api::HasAnalogOutputEvent) {
        event.output = true;
    }
    fn analog_output(&self, _: &dyn LevelHost, event: &mut mod_api::AnalogOutputEvent) {
        event.output = 9;
    }
}

/// A barrel whose comparator signal is its count of filled slots, read from the level
/// (`CraftingTableBlockEntity.getAnalogOutputSignal` in Visual Workbench).
#[derive(Clone)]
struct Tally;

#[mod_api::horizon_part]
impl BlockPart for Tally {
    fn analog_output(&self, level: &dyn LevelHost, event: &mut mod_api::AnalogOutputEvent) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        if let Some(items) = level.block_entity_items(pos) {
            event.output = items.iter().flatten().count() as i32;
        }
    }
}

#[mod_api::horizon_part]
impl BlockPart for Source {
    fn is_signal_source(&self, _: &dyn LevelHost, event: &mut mod_api::IsSignalSourceEvent) {
        event.source = true;
    }
}

/// Hay that throws whoever lands on it up at half speed.
#[derive(Clone)]
struct Springy;

#[mod_api::horizon_part]
impl BlockPart for Springy {
    fn bounce_restitution(
        &self,
        _: mod_api::LevelSide,
        event: &mut mod_api::BounceRestitutionEvent<'_>,
    ) {
        event.factor = 1.0;
    }
    fn bounce_on(
        &self,
        _: &mut dyn mod_api::LevelRandomHost,
        event: &mut mod_api::BounceOnEvent<'_>,
    ) {
        event.movement[1] = 0.5;
    }
}

struct Gadgets;

#[mod_api::__subscriptions]
impl Hooks for Gadgets {
    fn register(&self, r: &mut dyn Registrar, _: &mod_api::RegistrationContext) {
        let grass = r.block_key("minecraft:grass_block");
        r.block_part(grass, Snowy);
        let poppy = r.block_key("minecraft:poppy");
        r.block_part(poppy, Standing);
        let dandelion = r.block_key("minecraft:dandelion");
        r.block_part(dandelion, Rooted);
        let stone = r.block_key("minecraft:stone");
        r.block_part(stone, Gauge);
        let gold = r.block_key("minecraft:gold_block");
        r.block_part(gold, Source);
        let hay = r.block_key("minecraft:hay_block");
        r.block_part(hay, Springy);
        let barrel = r.block_key("minecraft:barrel");
        r.block_part(barrel, Tally);
    }
}

/// `isolated` for the parts of [`Gadgets`]: the same child-process run, with only those parts.
fn isolated_gadgets(name: &str, body: impl FnOnce(&mut Game<'_>)) {
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        &format!("game::neoforge_coverage_blocks_tests::{name}"),
        "HORIZON_COVERAGE_BLOCKS_CHILD",
        &["valid"],
    ) {
        return;
    }
    crate::entry::install_client_hooks();
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("gadgets", Box::new(Gadgets))].into();
    mod_platform::__private::install(mods.clone());
    crate::game::api_values::install_parts(&mods).unwrap();
    with_game(|game| {
        game.options.dedicated = Some(Vec::new());
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        body(game)
    });
}

fn property_of(game: &Game<'_>, pos: [i32; 3], key: &str) -> String {
    let state = game.world.block(pos[0], pos[1], pos[2]);
    game.pack.assets.registry.state(state).unwrap().properties[key].to_string()
}

#[test]
#[ignore = "daily"]
fn a_block_part_answers_a_neighbour_change_with_its_own_shape() {
    isolated_gadgets("a_block_part_answers_a_neighbour_change_with_its_own_shape", |game| {
        let registry = game.pack.assets.registry;
        let grass = registry.default_state("minecraft:grass_block").unwrap();
        let stone = registry.default_state("minecraft:stone").unwrap();
        game.level_set([5, 64, 5], grass).unwrap();
        // Vanilla's grass is snowy only under snow; a stone above is no snow, so the part's
        // answer is the only way it turns snowy.
        game.level_set([5, 65, 5], stone).unwrap();
        assert_eq!(property_of(game, [5, 64, 5], "snowy"), "true");
    });
}

#[test]
#[ignore = "daily"]
fn a_plant_part_answers_survival_and_the_ground_rule_in_a_real_level() {
    isolated_gadgets("a_plant_part_answers_survival_and_the_ground_rule_in_a_real_level", |game| {
        let registry = game.pack.assets.registry;
        let state = |name: &str| registry.default_state(name).unwrap();
        game.world.set(5, 64, 5, state("minecraft:stone")).unwrap();
        // The dandelion's part says it survives on stone, which vanilla refuses for a
        // flower; the allium has no part and vanilla's answer stands.
        assert!(game.level_can_survive([5, 65, 5], state("minecraft:dandelion")));
        assert!(!game.level_can_survive([5, 65, 5], state("minecraft:allium")));
        // The poppy has only a may-place-on part, which the survival rule asks for its ground.
        assert!(game.level_can_survive([5, 65, 5], state("minecraft:poppy")));
    });
}


#[test]
#[ignore = "daily"]
fn a_block_part_gives_a_comparator_its_analog_signal_and_the_comparator_reads_it() {
    isolated_gadgets("a_block_part_gives_a_comparator_its_analog_signal_and_the_comparator_reads_it", |game| {
        game.set_allow_commands(true);
        game.build_registries();
        assert!(game.run_command("setblock 5 64 5 minecraft:stone"));
        // The comparator faces west, so it reads the stone beside it.
        assert!(game.run_command("setblock 6 64 5 minecraft:comparator[facing=west]"));
        let comparator = BlockPos::new(6, 64, 5);
        game.with_level(|b, level, ticks| b.scheduled_block_tick(level, ticks, comparator));
        assert_eq!(game.block_ticks.comparator_outputs.get(&comparator).copied().unwrap_or(0), 9);
    });
}

#[test]
#[ignore = "daily"]
fn a_block_part_reads_the_block_entitys_items_for_its_comparator_signal() {
    isolated_gadgets(
        "a_block_part_reads_the_block_entitys_items_for_its_comparator_signal",
        |game| {
            game.set_allow_commands(true);
            game.build_registries();
            // Three slots of one dirt: vanilla's barrel gives 1 (one 64th of a slot in 27 is
            // more than nothing), the part counts 3.
            assert!(game.run_command("setblock 5 64 5 minecraft:barrel{Items:[{Slot:0b,id:\"minecraft:dirt\",count:1},{Slot:4b,id:\"minecraft:dirt\",count:1},{Slot:26b,id:\"minecraft:dirt\",count:1}]}"));
            let items =
                game.with_level(|_, level, _| LevelHost::block_entity_items(level, [5, 64, 5]));
            let items = items.unwrap();
            assert_eq!(items.len(), 27);
            assert_eq!(items.iter().flatten().count(), 3);
            assert!(items[4].is_some() && items[5].is_none());
            assert_eq!(
                game.with_level(|_, level, _| LevelHost::block_entity_items(level, [7, 64, 5])),
                None
            );
            assert!(game.run_command("setblock 6 64 5 minecraft:comparator[facing=west]"));
            let comparator = BlockPos::new(6, 64, 5);
            game.with_level(|b, level, ticks| b.scheduled_block_tick(level, ticks, comparator));
            assert_eq!(
                game.block_ticks
                    .comparator_outputs
                    .get(&comparator)
                    .copied()
                    .unwrap_or(0),
                3
            );
        },
    );
}

#[test]
#[ignore = "daily"]
fn a_block_part_connects_a_redstone_wire_as_a_signal_source() {
    isolated_gadgets("a_block_part_connects_a_redstone_wire_as_a_signal_source", |game| {
        game.set_allow_commands(true);
        game.build_registries();
        for x in [6, 9] {
            assert!(game.run_command(&format!("setblock {x} 63 5 minecraft:stone")));
        }
        // Gold is a source by the part; iron is not, and the wire beside it stays unconnected.
        assert!(game.run_command("setblock 5 64 5 minecraft:gold_block"));
        assert!(game.run_command("setblock 6 64 5 minecraft:redstone_wire"));
        assert!(game.run_command("setblock 8 64 5 minecraft:iron_block"));
        assert!(game.run_command("setblock 9 64 5 minecraft:redstone_wire"));
        assert_eq!(property_of(game, [6, 64, 5], "west"), "side");
        assert_eq!(property_of(game, [9, 64, 5], "west"), "none");
    });
}

/// The highest the player gets once they have landed on `floor` from a fall of several blocks.
fn highest_after_landing(game: &mut Game<'_>, floor: &str) -> f64 {
    game.world
        .chunks
        .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
    let state = game.pack.assets.registry.default_state(floor).unwrap();
    game.world.set(5, 64, 5, state).unwrap();
    let mut player = PlayerMotion::new(game.motion, Vec3::new(5.5, 70.0, 5.5)).unwrap();
    player.entity_id = 3;
    let mut world = horizon_client::motion::MotionWorld {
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
    let mut highest = f64::MIN;
    // The fall takes about a second; the bounce, if any, is after it. The server's level
    // scope is what lets a landing reach the mods' bounce parts.
    let dimension = game.dim.id();
    horizon_client::block_contact::in_level(Some(dimension), || {
        for tick in 0..90 {
            world
                .controlled_simulation_tick(horizon_client::sprint::Keys::default())
                .unwrap();
            if tick >= 40 {
                highest = highest.max(world.player.position.y);
            }
        }
    });
    highest
}

#[test]
#[ignore = "daily"]
fn a_block_part_throws_a_player_who_lands_on_its_block() {
    isolated_gadgets("a_block_part_throws_a_player_who_lands_on_its_block", |game| {
        // The landing asks the parts through the block contact hooks, which the client's
        // install does not bind.
        crate::game::native_hooks::install_block_contact_hooks();
        // Vanilla dirt does not bounce a player; the hay's part sends the player up from the
        // landing, so they rise above the block's top at y 65.
        let dirt = highest_after_landing(game, "minecraft:dirt");
        let hay = highest_after_landing(game, "minecraft:hay_block");
        assert!(dirt < 65.1, "dirt keeps the player on the ground: {dirt}");
        assert!(hay > 65.3, "the hay throws the player up: {hay}");
    });
}

// ------------------------------------------------------------------ block_step_on

const STEP_MUD: &str = "step_test:mud";

/// (dimension, entity, kind, block state ordinal, position) of a `block_step_on`.
type Step = (String, i32, String, u16, [i32; 3]);

/// A mod's block shaped like stone, and what its listener heard stepped on.
struct StepListener(Arc<Mutex<Vec<Step>>>);

#[mod_api::__subscriptions]
impl Hooks for StepListener {
    fn blocks(&self, _: &mod_api::RegistrationContext, event: &mut mod_api::BlocksEvent<'_>) {
        event
            .blocks
            .push(mod_api::Block::new(STEP_MUD, "minecraft:stone"));
    }
    fn block_step_on(&self, event: &mut mod_api::BlockStepOnEvent<'_>) {
        self.0.lock().unwrap().push((
            event.dimension.to_owned(),
            event.entity,
            event.kind.to_owned(),
            event.state.ordinal(),
            event.position,
        ));
    }
}

#[test]
#[ignore = "daily"]
fn a_player_stepping_on_a_mods_block_is_heard_with_the_block_it_stands_on() {
    if crate::game::native_entity_refs::tests::run_fresh_cases(
        "game::neoforge_coverage_blocks_tests::a_player_stepping_on_a_mods_block_is_heard_with_the_block_it_stands_on",
        "HORIZON_COVERAGE_STEP_CHILD",
        &["valid"],
    ) {
        return;
    }
    crate::entry::install_client_hooks();
    let heard = Arc::new(Mutex::new(Vec::new()));
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new(
        "step_test",
        Box::new(StepListener(heard.clone())),
    )]
    .into();
    mod_platform::__private::install(mods.clone());
    crate::game::api_values::install_parts(&mods).unwrap();
    crate::game::native_hooks::install_block_contact_hooks();
    let base = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let root = crate::game::mods::content_root(&base, &Default::default())
        .unwrap()
        .prepared()
        .to_path_buf();
    crate::game::native_entity_refs::tests::with_game_at(root, |game| {
        game.world
            .chunks
            .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
        let registry = game.pack.assets.registry;
        let mud = registry.default_state(STEP_MUD).unwrap();
        let stone = registry.default_state("minecraft:stone").unwrap();
        for z in 0..10 {
            game.world.set(5, 63, z, mud).unwrap();
            game.world.set(9, 63, z, stone).unwrap();
        }
        let keys = horizon_client::sprint::Keys {
            forward: true,
            ..Default::default()
        };
        let dimension = game.dim.id();
        let walked = horizon_client::block_contact::in_level(Some(dimension), || {
            simulate(game, Vec3::new(5.5, 64.0, 0.5), keys, 40)
        });
        assert!(walked.z > 3.0, "the player walked over the mod's block: {walked:?}");
        let steps: Vec<Step> = std::mem::take(&mut *heard.lock().unwrap());
        assert!(!steps.is_empty(), "the mod heard the step");
        for (dim, entity, kind, state, [x, y, z]) in &steps {
            assert_eq!(dim.as_str(), dimension);
            assert_eq!(*entity, 3, "the walking player");
            assert_eq!(kind, "minecraft:player");
            // The ordinal is the state within its block: a stone-shaped block without properties has its default at 0.
            assert_eq!(*state, 0, "the default state of the mod's block");
            assert_eq!((*x, *y), (5, 63));
            assert!((0..10).contains(z));
        }
        assert!(
            steps.iter().any(|(_, _, _, _, [_, _, z])| *z >= 3),
            "steps along the walk: {steps:?}"
        );
        // Vanilla stone is not a mod block: walking on it tells the mod nothing.
        let on_stone = horizon_client::block_contact::in_level(Some(dimension), || {
            simulate(game, Vec3::new(9.5, 64.0, 0.5), keys, 40)
        });
        assert!(on_stone.z > 3.0, "{on_stone:?}");
        assert!(heard.lock().unwrap().is_empty(), "vanilla stone steps are not reported");
    });
}

/// A pond (one water source on stone, air above) in a snowy column, random-ticked until the
/// column is drawn: whether it froze and what the mod heard.
fn cold_pond(cancel: bool) -> (String, Vec<String>) {
    let mut ended = String::new();
    let mut heard = Vec::new();
    with_probe(|game, probe| {
        for cx in -1..=1 {
            for cz in -1..=1 {
                let mut chunk = Chunk::empty(cx, cz);
                chunk.lit = true;
                game.world.chunks.insert((cx, cz), Arc::new(chunk));
                let _ = game.block_ticks.add_empty_chunk(ChunkPos::new(cx, cz));
            }
        }
        super::growth::install_live_features(&game.res, &game.pack, &game.options, &Default::default());
        command(game, "fillbiome 0 56 0 15 72 15 minecraft:snowy_plains");
        command(game, "gamerule random_tick_speed 4096");
        command(game, "fill 0 62 0 15 62 15 stone");
        command(game, "setblock 5 63 5 minecraft:water");
        game.update_chunk_tickets();
        probe.cancels(cancel);
        for _ in 0..400 {
            game.tick_blocks().unwrap();
            if block_at(game, [5, 63, 5]) == "minecraft:ice" {
                break;
            }
        }
        ended = block_at(game, [5, 63, 5]);
        heard = probe.take().into_iter().filter(|l| l.starts_with("form ")).collect();
    });
    (ended, heard)
}

/// `Biome.shouldFreeze` at a random tick: a lone water source under open sky in a snowy biome
/// turns to ice and the mod hears the old and new state; a cancelling mod keeps the water.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_pond_freeze_and_can_keep_it_water() {
    let (ended, heard) = cold_pond(false);
    assert_eq!(ended, "minecraft:ice");
    assert!(heard.len() == 1 && heard[0].starts_with("form BlockPos { x: 5, y: 63, z: 5 }"), "{heard:?}");
    let (ended, heard) = cold_pond(true);
    assert_eq!(ended, "minecraft:water");
    assert!(!heard.is_empty(), "the mod was asked");
}
