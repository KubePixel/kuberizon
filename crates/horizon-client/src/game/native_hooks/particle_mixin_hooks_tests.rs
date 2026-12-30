#![cfg(test)]
//! The hooks for vanilla members Fabric mods patch with Mixin: `block_animate_tick`
//! (`Block.animateTick` of any block), `particle_created` (`ParticleEngine.createParticle`),
//! `rain_particle` (`WeatherEffectRenderer.tickRainParticles`), `lightmap_colors`
//! (`LightTexture.updateLightTexture`), `client_entity_event` (`Entity.handleEntityEvent`) and
//! `map_created` (`MapItemSavedData.<init>`), each on the game's own code.
use crate::game::native_entity_refs::tests::with_game;
use horizon_client::{
    animate_tick::{AnimateContext, AnimateTables, animate_scene},
    chunk::Chunk,
    items::ItemStack,
    particles::{ParticleEngine, ParticleLevel, ParticleOptions, ParticleType},
};
use mod_api::{BlockPos, ClientHost, Flow, Hooks, ModEntry, ServerHost};
use std::sync::{Arc, Mutex};

/// What the mod heard, and what it answers.
#[derive(Clone, Default)]
struct Listener {
    /// Blocks `block_animate_tick` heard, by position.
    animated: Arc<Mutex<Vec<BlockPos>>>,
    /// Particles `particle_created` heard, by id.
    created: Arc<Mutex<Vec<String>>>,
    /// Their `source`, `source_entity` and `source_data`, in the same order.
    sources: Arc<Mutex<Vec<(String, Option<i32>, Option<i32>)>>>,
    /// Entity events heard: entity, type, event.
    events: Arc<Mutex<Vec<(u32, String, i8)>>>,
    /// Maps heard: id, centre, scale, dimension.
    maps: Arc<Mutex<Vec<(i32, [i32; 2], u8, String)>>>,
    /// Whether each hook cancels or changes what it is told.
    answer: Arc<Mutex<bool>>,
}
#[mod_api::__subscriptions]
impl Hooks for Listener {
    fn block_animate_tick(&self, event: &mut mod_api::BlockAnimateTickEvent) -> Flow {
        self.animated.lock().unwrap().push(event.pos);
        self.flow()
    }
    fn particle_created(&self, event: &mut mod_api::ParticleCreatedEvent<'_>) -> Flow {
        self.created
            .lock()
            .unwrap()
            .push(event.particle.to_string());
        self.sources.lock().unwrap().push((
            event.source.to_string(),
            event.source_entity,
            event.source_data,
        ));
        if *self.answer.lock().unwrap() {
            if event.particle == "minecraft:flame" {
                return Flow::Cancel;
            }
            if event.particle == "minecraft:poof" {
                *event.replacement = Some("minecraft:flame".to_owned());
                return Flow::Continue;
            }
            *event.color = [0.25, 0.5, 0.75, 1.0];
            event.size *= 3.0;
        }
        Flow::Continue
    }
    fn particle_traits(&self, event: &mut mod_api::ParticleTraitsEvent<'_>) {
        if *self.answer.lock().unwrap() {
            *event.light = Some(240);
            event.lifetime = 77;
        }
    }
    fn rain_particle(&self, event: &mut mod_api::RainParticleEvent<'_>) -> Flow {
        if *self.answer.lock().unwrap() {
            if event.position[0] < 0.0 {
                return Flow::Cancel;
            }
            *event.particle = "minecraft:flame".to_owned();
        }
        Flow::Continue
    }
    fn lightmap_colors(&self, event: &mut mod_api::LightmapColorsEvent<'_>) {
        if *self.answer.lock().unwrap() {
            // A red tint on the full sky light and no block light texel.
            let texel = 15 * 16 * 4;
            event.pixels[texel] = 255;
            event.pixels[texel + 1] = (event.sky_factor * 10.0) as u8;
            event.pixels[texel + 2] = event.block_factor as u8;
        }
    }
    fn client_entity_event(
        &self,
        _: &mut dyn ClientHost,
        event: &mut mod_api::ClientEntityEventEvent<'_>,
    ) -> Flow {
        self.events
            .lock()
            .unwrap()
            .push((event.entity, event.kind.to_string(), event.event));
        self.flow()
    }
    fn map_created(&self, _: &mut dyn ServerHost, event: &mut mod_api::MapCreatedEvent<'_>) {
        self.maps.lock().unwrap().push((
            event.id,
            event.center,
            event.scale,
            event.dimension.to_string(),
        ));
    }
}

impl Listener {
    /// Cancel when the test asks for answers.
    fn flow(&self) -> Flow {
        if *self.answer.lock().unwrap() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

fn with_listener(test: impl FnOnce(&mut crate::game::Game<'_>, &Listener)) {
    let listener = Listener::default();
    let mods: mod_api::Mods = vec![ModEntry::new("mixins", Box::new(listener.clone()))].into();
    crate::entry::install_client_hooks();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        with_game(|game| {
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            test(game, &listener);
        });
    });
}

/// The particle types `picks` display tick picks of the block at `pos` ask for.
fn animated(game: &crate::game::Game<'_>, pos: [i32; 3], picks: u32) -> Vec<ParticleType> {
    let mut engine = ParticleEngine::new(
        &horizon_assets::resource_source::ResourceSource::directory(game.options.resources.clone()),
        &Default::default(),
        &Default::default(),
    );
    engine.seed_randoms(5, 9, 0);
    engine.camera = [2.5, 64.0, 2.5];
    engine.created_requests = Some(Vec::new());
    let ctx = AnimateContext {
        enchant_power: &game.ambience.enchant_power,
        world: &game.world,
        facts: game.res.facts(),
        collision: game.res.collision(),
        biomes: game.res.biomes(),
        registry: game.pack.assets.registry,
        raining_at: &|_| false,
        height_no_leaves: &|_| 0,
        firefly_bush_sounds: false,
        creaking_active: false,
        sky_darken: 0,
        marker: None,
        model_offset: &|_, _, _| None,
        gateway_particles: &|_, _| 0,
        thundering: false,
        ultrawarm: false,
        loop_context: None,
    };
    // The test game runs as a server, which loads no display tick tables of its own.
    let tables = AnimateTables::load(&game.options.resources, game.pack.assets.registry).unwrap();
    animate_scene(&tables, &mut engine, &ctx, &[pos], picks);
    let requests = engine.created_requests.take().unwrap();
    requests.iter().map(|(options, ..)| options.ty).collect()
}

/// `Block.animateTick` of a vanilla torch: each pick asks the mods first, and a cancel keeps the
/// torch's smoke and flame out.
#[test]
#[ignore = "daily"]
fn a_mod_hears_and_cancels_a_vanilla_blocks_display_tick() {
    with_listener(|game, listener| {
        let torch = game.pack.assets.registry;
        let torch = torch.default_state("minecraft:torch").unwrap();
        game.world.set(2, 64, 2, torch).unwrap();
        let drawn = animated(game, [2, 64, 2], 3);
        assert_eq!(
            drawn,
            [ParticleType::Smoke, ParticleType::Flame].repeat(3),
            "a torch's own smoke and flame each pick"
        );
        assert_eq!(
            *listener.animated.lock().unwrap(),
            [BlockPos::new(2, 64, 2); 3]
        );
        *listener.answer.lock().unwrap() = true;
        assert_eq!(animated(game, [2, 64, 2], 3), []);
        assert_eq!(listener.animated.lock().unwrap().len(), 6);
    });
}

/// The live particles once the engine has taken the queued ones in.
fn live(game: &mut crate::game::Game<'_>) -> Vec<(ParticleType, [f32; 4], f32, u32, i32)> {
    let level = ParticleLevel {
        world: &game.world,
        facts: game.res.facts(),
        collision: game.collision,
        player: None,
        cached_chunk: std::cell::Cell::new(None),
        entities: None,
    };
    game.particles.tick(&level);
    let live = game
        .particles
        .live()
        .map(|p| {
            let light = game.particles.snapshot(p).quad.unwrap().light;
            (p.ty, p.rgba, p.size, light, p.lifetime)
        })
        .collect();
    game.particles.clear();
    live
}

/// `ParticleLevelReader::block_state_string`: a provider's tick reads a block with its properties.
#[test]
#[ignore = "daily"]
fn a_particles_level_tells_a_blocks_state() {
    with_listener(|game, _| {
        let registry = game.pack.assets.registry;
        let cauldron = (0..registry.len() as u32)
            .map(horizon_world::registry::BlockStateId)
            .find(|id| {
                registry.state(*id).unwrap().serialized() == "minecraft:water_cauldron[level=2]"
            });
        game.world.set(3, 63, 3, cauldron.unwrap()).unwrap();
        let level = ParticleLevel {
            world: &game.world,
            facts: game.res.facts(),
            collision: game.collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
            entities: None,
        };
        let reader: &dyn mod_api::ParticleLevelReader = &level;
        let told = [3, 4].map(|x| reader.block_state_string([x, 63, 3]));
        assert_eq!(told, ["minecraft:water_cauldron[level=2]", "minecraft:air"]);
    });
}

/// `particle_material`: a mod sees which block a crumb is of and makes another particle of it, or
/// none; what carries no block is not asked about.
#[test]
#[ignore = "daily"]
fn a_mod_replaces_a_particle_by_the_block_it_is_made_of() {
    #[derive(Clone, Default)]
    struct Materials(Arc<Mutex<Vec<String>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Materials {
        fn particle_material(&self, event: &mut mod_api::ParticleMaterialEvent<'_>) -> Flow {
            let line = format!("{} {}", event.particle, event.material);
            self.0.lock().unwrap().push(line);
            match event.material {
                "minecraft:sand" => *event.replacement = Some("minecraft:flame".to_owned()),
                "minecraft:dirt" => return Flow::Cancel,
                _ => {}
            }
            Flow::Continue
        }
    }
    let heard = Materials::default();
    let mods = vec![ModEntry::new("materials", Box::new(heard.clone()))];
    mod_platform::testing::with_mods(mods.into(), || {
        // A client's game: a server's knows no block sprites.
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.particles.created_requests = None;
            game.particles.requested = None;
            game.particles.clear();
            game.particles.camera = [0.5, 70.0, 0.5];
            game.world
                .chunks
                .insert((0, 0), Arc::new(Chunk::empty(0, 0)));
            let smoke = ParticleOptions::simple(ParticleType::Smoke);
            game.particles.add(&smoke, [0.5, 70.0, 0.5], [0.0; 3]);
            assert_eq!(live(game).len(), 1);
            assert!(heard.0.lock().unwrap().is_empty());
            // A mace's smash throws up dust pillars of the ground.
            let mut smash = |block: &str| {
                let state = game.pack.assets.registry.default_state(block).unwrap();
                game.world.set(8, 69, 8, state).unwrap();
                game.particles.clear();
                game.smash_dust(horizon_core::position::BlockPos::new(8, 69, 8), 100);
                let lines = std::mem::take(&mut *heard.0.lock().unwrap());
                assert!(!lines.is_empty());
                let wanted = format!("minecraft:dust_pillar {block}");
                assert!(lines.iter().all(|line| *line == wanted), "{lines:?}");
                let made = live(game);
                assert!(made.iter().all(|p| p.0 == made[0].0));
                (lines.len() == made.len(), made.first().map(|p| p.0))
            };
            assert_eq!(smash("minecraft:sand"), (true, Some(ParticleType::Flame)));
            assert_eq!(smash("minecraft:dirt"), (false, None));
            assert_eq!(
                smash("minecraft:stone"),
                (true, Some(ParticleType::DustPillar))
            );
        });
    });
}

/// `ParticleEngine.createParticle`: every particle made asks the mods, which can cancel it or
/// recolour and rescale it.
#[test]
#[ignore = "daily"]
fn a_mod_cancels_or_recolours_each_particle_as_it_is_made() {
    with_listener(|game, listener| {
        game.particles.created_requests = None;
        game.particles.requested = None;
        game.particles.clear();
        game.particles.camera = [0.5, 70.0, 0.5];
        let at = [0.5, 70.0, 0.5];
        let flame = ParticleOptions::simple(ParticleType::Flame);
        let smoke = ParticleOptions::simple(ParticleType::Smoke);
        game.particles.add(&flame, at, [0.0; 3]);
        game.particles.add(&smoke, at, [0.0; 3]);
        let vanilla = live(game);
        assert_eq!(
            vanilla.iter().map(|p| p.0).collect::<Vec<_>>(),
            [ParticleType::Flame, ParticleType::Smoke]
        );
        let smoke_size = vanilla[1].2;
        *listener.answer.lock().unwrap() = true;
        game.particles.add(&flame, at, [0.0; 3]);
        game.particles.add(&smoke, at, [0.0; 3]);
        let edited = live(game);
        assert_eq!(edited.len(), 1, "the flame was cancelled");
        assert_eq!(edited[0].0, ParticleType::Smoke);
        assert_eq!(edited[0].1, [0.25, 0.5, 0.75, 1.0]);
        // Same seeds: the smoke drew its size before the mod tripled it.
        assert!(edited[0].2 > smoke_size * 2.0);
        // Full sky light and no block light around it; the mod's block light alone replaces both.
        assert_eq!((vanilla[1].3, edited[0].3), (240 << 16, 240));
        assert_eq!(edited[0].4, 77);
        assert_eq!(
            *listener.created.lock().unwrap(),
            ["minecraft:flame", "minecraft:smoke"].repeat(2)
        );
        // A poof swapped for a flame in place: the flame is made at once and not asked about.
        game.particles
            .add(&ParticleOptions::simple(ParticleType::Poof), at, [0.0; 3]);
        let swapped = live(game);
        assert_eq!(
            swapped.iter().map(|p| p.0).collect::<Vec<_>>(),
            [ParticleType::Flame]
        );
        assert_eq!(
            listener.created.lock().unwrap().last().map(String::as_str),
            Some("minecraft:poof")
        );
    });
}

/// `LevelEventHandler.levelEvent` 2002 and 2007: a potion's splash tells `particle_created` it
/// made its 8 crumbs and 100 spell particles, with the event's data (the potion's colour before
/// each particle's random darkening), and a particle no caller marked is `unknown`.
#[test]
#[ignore = "daily"]
fn a_potion_splash_names_its_level_event_as_the_source() {
    with_listener(|game, listener| {
        game.particles.created_requests = None;
        game.particles.requested = None;
        game.particles.clear();
        game.particles.camera = [0.5, 64.0, 0.5];
        game.potion_splash_particles(
            horizon_core::position::BlockPos::new(0, 64, 0),
            0x38_5DC6,
            false,
        );
        game.potion_splash_particles(
            horizon_core::position::BlockPos::new(0, 64, 0),
            0xF8_2423,
            true,
        );
        game.particles.add(
            &ParticleOptions::simple(ParticleType::Flame),
            [0.5, 64.0, 0.5],
            [0.0; 3],
        );
        let sources = listener.sources.lock().unwrap().clone();
        let count = |source: &str| sources.iter().filter(|s| s.0 == source).count();
        assert_eq!(count("level_event:2002"), 108);
        assert_eq!(count("level_event:2007"), 108);
        assert_eq!(sources.len(), 217);
        assert_eq!(sources.last(), Some(&("unknown".to_owned(), None, None)));
        assert!(sources.iter().all(|s| s.1.is_none()));
        assert!(sources[..108].iter().all(|s| s.2 == Some(0x38_5DC6)));
        assert!(sources[108..216].iter().all(|s| s.2 == Some(0xF8_2423)));
        game.particles.clear();
    });
}

/// `WeatherEffectRenderer.tickRainParticles`: the rain's splash asks the mods, which can cancel
/// it or name another particle.
#[test]
#[ignore = "daily"]
fn a_mod_cancels_or_replaces_a_rain_splash() {
    with_listener(|_, listener| {
        use horizon_client::particles::hooks::rain_particle;
        let rain = || ParticleOptions::simple(ParticleType::Rain);
        let kept = rain_particle(rain(), [-3.5, 64.0, 2.5]).unwrap();
        assert_eq!(kept.ty, ParticleType::Rain);
        *listener.answer.lock().unwrap() = true;
        assert!(rain_particle(rain(), [-3.5, 64.0, 2.5]).is_none());
        let replaced = rain_particle(rain(), [3.5, 64.0, 2.5]).unwrap();
        assert_eq!(replaced.ty, ParticleType::Flame);
        assert_eq!(replaced.mod_particle, None);
    });
}

/// `LightTexture.updateLightTexture`: the CPU lightmap is the mods' to recolour, with the sky and
/// block light factors; Full Bright stays white.
#[test]
#[ignore = "daily"]
fn a_mod_recolours_the_lightmap() {
    with_listener(|_, listener| {
        use horizon_client::gfx::Renderer;
        let sky = horizon_client::environment::Sky {
            sky_light_factor: 0.5,
            ..Default::default()
        };
        let inputs = [0.0, 0.5, 0.0, 0.1, 0.0];
        let vanilla = Renderer::cpu_lightmap_pixels(&sky, inputs, false);
        *listener.answer.lock().unwrap() = true;
        let edited = Renderer::cpu_lightmap_pixels(&sky, inputs, false);
        let texel = 15 * 16 * 4;
        assert_eq!(edited[texel..texel + 3], [255, 5, 1]);
        assert_eq!(
            edited[..texel],
            vanilla[..texel],
            "the other texels stay vanilla's"
        );
        assert_eq!(
            Renderer::cpu_lightmap_pixels(&sky, inputs, true),
            [255; 1024],
            "Full Bright is not asked"
        );
    });
}

/// `Entity.handleEntityEvent` on a server's client: the event packet of a known entity asks the
/// mods first, and a cancel drops it (the own player's reduced debug info switch stays as it was).
/// In a world the window runs, the broadcast event asks them too, and the cancel reaches the
/// window's own effects.
#[test]
#[ignore = "daily"]
fn a_mod_hears_and_cancels_a_client_entity_event() {
    use crate::game::{
        Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
    };
    use horizon_protocol::packets::play::{Clientbound as C, EntityEvent};
    let listener = Listener::default();
    let mods: mod_api::Mods = vec![ModEntry::new("mixins", Box::new(listener.clone()))].into();
    mod_platform::testing::with_mods(mods.clone(), || {
        crate::game::api_values::install_parts(&mods).unwrap();
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES")
                .expect("set HORIZON_TEST_RESOURCES to prepared resources"),
        );
        let settings = Settings::default();
        let loaded = load_resources(
            horizon_assets::resource_source::ResourceRoot::directory(root.clone()),
            Vec::new(),
            None,
            &root,
            &settings,
            std::time::Instant::now(),
            false,
            ExecutionRole::IntegratedServer,
            &Progress::new(),
            &mut |_, _| unreachable!(),
        )
        .unwrap();
        let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
        options.resources = root.clone();
        options.execution_role = ExecutionRole::Client;
        let source = horizon_assets::resource_source::ResourceSource::directory(root.clone());
        let mut game = Game::new(
            &loaded.resources,
            loaded.pack,
            loaded.gui.unwrap(),
            options,
            settings,
            Audio::silent(&source),
            None,
        )
        .unwrap();
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "EntityEventTest").unwrap();
        let own = game.remote.as_ref().unwrap().entity_id;
        let event = |event| C::EntityEvent(EntityEvent { id: own, event });
        game.handle_packet(event(22)).unwrap();
        assert!(game.remote.as_ref().unwrap().reduced_debug_info);
        *listener.answer.lock().unwrap() = true;
        game.handle_packet(event(23)).unwrap();
        assert!(
            game.remote.as_ref().unwrap().reduced_debug_info,
            "the cancelled 23 left it on"
        );
        // An entity the client does not track is not told.
        game.handle_packet(C::EntityEvent(EntityEvent {
            id: own + 1000,
            event: 23,
        }))
        .unwrap();
        let player = "minecraft:player".to_owned();
        assert_eq!(
            *listener.events.lock().unwrap(),
            [(own as u32, player.clone(), 22), (own as u32, player, 23)]
        );
    });
    // A world the window runs: the broadcast event asks the mods, and the cancel is answered.
    with_listener(|game, listener| {
        // The window that runs its own world is its own client.
        game.options.execution_role = crate::game::execution_role::ExecutionRole::Client;
        let at = [0.5, 64.0, 0.5];
        assert!(!game.lan_entity_event_told(7, 54, at, Some("minecraft:pig")));
        *listener.answer.lock().unwrap() = true;
        assert!(game.lan_entity_event_told(7, 54, at, Some("minecraft:pig")));
        assert_eq!(
            *listener.events.lock().unwrap(),
            vec![(7, "minecraft:pig".to_owned(), 54); 2]
        );
    });
}

/// `MapItemSavedData.<init>`: using an empty map tells the mods the new map's id, centre, scale
/// and dimension.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_new_map() {
    with_listener(|game, listener| {
        game.player = Some(
            horizon_client::motion::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::new(100.5, 64.0, -30.5),
            )
            .unwrap(),
        );
        game.creative = true;
        assert!(game.use_empty_map(&ItemStack::new("minecraft:map", 1)));
        let maps = listener.maps.lock().unwrap();
        assert_eq!(maps.len(), 1);
        let (id, center, scale, dimension) = &maps[0];
        // Scale 0: the centre of the 128-block cell (-64 to 63 shifted by 128s) the player is in.
        assert_eq!((*center, *scale), ([128, 0], 0));
        assert_eq!(dimension, "minecraft:overworld");
        assert!(game.maps.data.contains_key(id));
    });
}
