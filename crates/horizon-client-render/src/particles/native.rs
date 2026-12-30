//! Opt-in, compiled particle behavior. The ordinary engine still owns the
//! particle, its sprite set, interpolation, rendering and total count limits.
use super::{Particle, ParticleLevel, ParticleOptions};
use mod_api::{ModParticle, ParticleProvider};
use std::{collections::BTreeMap, fmt::Debug, sync::Arc, sync::OnceLock};

/// Requests made by one particle tick, submitted through normal spawn limits.
#[derive(Default)]
pub struct ParticleUpdate {
    /// An index in this particle's declared sprite set. Out-of-range is clamped.
    pub frame: Option<usize>,
    pub spawned: Vec<(ParticleOptions, [f64; 3], [f64; 3])>,
}

/// Owned behavior for a compiled native particle. Cloning a particle clones its
/// controller state. Do not retain world references; inspect `level` each tick.
pub trait ParticleController: Clone + Debug + Send + Sync + 'static {
    /// Call `particle.advance_age()` for ordinary lifetime/interpolation, or
    /// explicitly maintain those fields for an overridden source tick.
    fn tick(&mut self, particle: &mut Particle, level: &ParticleLevel<'_>) -> ParticleUpdate;
}

pub(super) trait Controller: Debug + Send + Sync {
    fn tick(&mut self, particle: &mut Particle, level: &ParticleLevel<'_>) -> ParticleUpdate;
    fn clone_box(&self) -> Box<dyn Controller>;
}
impl<T: ParticleController> Controller for T {
    fn tick(&mut self, particle: &mut Particle, level: &ParticleLevel<'_>) -> ParticleUpdate {
        ParticleController::tick(self, particle, level)
    }
    fn clone_box(&self) -> Box<dyn Controller> {
        Box::new(self.clone())
    }
}
impl Clone for Box<dyn Controller> {
    fn clone(&self) -> Self {
        self.clone_box()
    }
}

/// The mods' particle providers by type name: set once at start, before the resources first load,
/// and read by every engine built after.
static REGISTERED: OnceLock<BTreeMap<String, Arc<dyn ParticleProvider>>> = OnceLock::new();

/// Sets the native and wasm mods' particle providers (`register_particle_providers`), once, before
/// the resources first load; each engine then resolves its sprite sets' providers at every load.
/// False when already set.
pub fn register_particle_providers(providers: BTreeMap<String, Arc<dyn ParticleProvider>>) -> bool {
    REGISTERED.set(providers).is_ok()
}

/// The type names [`register_particle_providers`] kept (none before).
pub fn registered_particle_provider_names() -> Vec<String> {
    registered().keys().cloned().collect()
}

/// Whether any mod drives particles itself.
pub fn has_particle_providers() -> bool {
    !registered().is_empty()
}

/// What [`register_particle_providers`] set; none before.
pub(super) fn registered() -> &'static BTreeMap<String, Arc<dyn ParticleProvider>> {
    static NONE: BTreeMap<String, Arc<dyn ParticleProvider>> = BTreeMap::new();
    REGISTERED.get().unwrap_or(&NONE)
}

/// Turns a mod's [`mod_api::ParticleOptions`] (a `ModParticle::spawn_on_remove`) into the engine's:
/// the game owns the key table, so it sets this once at start.
type OptionsConverter = fn(&mod_api::ParticleOptions) -> Option<ParticleOptions>;
static CONVERTER: OnceLock<OptionsConverter> = OnceLock::new();

/// Sets how a provider particle's `spawn_on_remove` becomes an engine particle request, once.
/// False when already set.
pub fn register_particle_options_converter(convert: OptionsConverter) -> bool {
    CONVERTER.set(convert).is_ok()
}

/// How far from the origin a provider may move a particle: the world border's limit. Past it, or
/// not a number, the particle expires rather than reach the renderer.
const LIMIT: f64 = 3.0e7;

/// The controller of a particle of a mod's code-defined type. It owns the particle's behaviour for
/// the engine: age and expiry stay the engine's, the motion is the provider's. Holds the provider
/// the type resolved to when its sprite sets loaded, so a tick dispatches straight to it.
#[derive(Clone)]
pub(super) struct Provided {
    provider: Arc<dyn ParticleProvider>,
    /// `ModParticle::state`, kept from one tick to the next.
    state: [f64; 4],
    /// The frame of the sprite set drawn, as the provider last saw it.
    frame: u32,
    /// `ModParticle::physics`, `spawn_on_remove`, kept from one tick to the next.
    physics: bool,
    spawn_on_remove: Option<mod_api::ParticleOptions>,
    /// The spawn's `params`, copied into each tick's view.
    params: Vec<f32>,
    /// `ModParticle::rotation`, `flip`, kept from one tick to the next.
    rotation: Option<[f32; 4]>,
    flip: [bool; 2],
}
impl Debug for Provided {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Provided")
            .field("state", &self.state)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}
impl Provided {
    pub(super) fn new(provider: Arc<dyn ParticleProvider>, frame: u32, params: Vec<f32>) -> Self {
        Self {
            provider,
            state: [0.0; 4],
            frame,
            physics: false,
            spawn_on_remove: None,
            params,
            rotation: None,
            flip: [false; 2],
        }
    }
    /// `ParticleProvider::created` for the `particle` just made; the frame it chose.
    pub(super) fn created(&mut self, particle: &mut Particle) -> Option<usize> {
        let mut view = self.view(particle);
        self.provider.created(&mut view);
        view.previous = view.position;
        self.settle(particle, view, None).frame
    }
    /// `particle` as its provider reads and writes it.
    fn view(&mut self, particle: &Particle) -> ModParticle {
        ModParticle {
            position: particle.position,
            previous: particle.previous,
            velocity: particle.velocity,
            age: particle.age,
            lifetime: particle.lifetime,
            size: particle.size,
            rgba: particle.rgba,
            frame: self.frame,
            removed: false,
            state: self.state,
            physics: self.physics,
            on_ground: self.physics && particle.on_ground,
            spawn_on_remove: self.spawn_on_remove.take(),
            // A copy: a tick's edits are not kept (no allocation for a particle without params).
            params: self.params.clone(),
            emissive: particle.light == super::Light::FullBright,
            bbox: [particle.bb_width, particle.bb_height],
            roll: particle.roll,
            previous_roll: particle.o_roll,
            rotation: self.rotation,
            flip: self.flip,
        }
    }
    /// Takes over what the provider wrote in `view`; a move is collided in `level`.
    fn settle(
        &mut self,
        particle: &mut Particle,
        mut view: ModParticle,
        level: Option<&ParticleLevel<'_>>,
    ) -> ParticleUpdate {
        let from = particle.position;
        self.spawn_on_remove = view.spawn_on_remove.take();
        if view.emissive != (particle.light == super::Light::FullBright) {
            particle.set_full_bright(view.emissive);
        }
        let finite = |v: &[f64; 3]| v.iter().all(|c| c.abs() <= LIMIT);
        if !finite(&view.position)
            || !finite(&view.previous)
            || !finite(&view.velocity)
            || !view.size.is_finite()
            || !view.rgba.iter().all(|c| c.is_finite())
            || !view.bbox.iter().all(|c| c.is_finite())
            || !view.roll.is_finite()
            || !view.previous_roll.is_finite()
            || !view.rotation.iter().flatten().all(|c| c.is_finite())
        {
            particle.remove();
            return ParticleUpdate::default();
        }
        if view.removed {
            // Its writes are dropped, so what it leaves behind is where it was drawn last.
            particle.remove();
            return self.leave_behind(particle.position);
        }
        particle.previous = view.previous;
        particle.velocity = view.velocity;
        particle.lifetime = view.lifetime;
        // `setSize`: the box `Particle.move` collides; the position below re-centres it.
        particle.bb_width = view.bbox[0].clamp(0.0, 16.0);
        particle.bb_height = view.bbox[1].clamp(0.0, 16.0);
        particle.roll = view.roll;
        particle.o_roll = view.previous_roll;
        if view.rotation != self.rotation {
            self.rotation = view.rotation;
            particle.orientation = match view.rotation.map(glam::Quat::from_array) {
                Some(q) if q.length_squared() > 0.0 => {
                    super::polytone_gpu::Orientation::Turned(q.normalize())
                }
                _ => super::polytone_gpu::Orientation::Camera,
            };
        }
        // Swapped, not set: a crumb shows a part of its sprite.
        for axis in 0..2 {
            if view.flip[axis] != self.flip[axis] {
                particle.uv.swap(axis, axis + 2);
            }
        }
        self.flip = view.flip;
        self.physics = view.physics;
        if let Some(level) = level.filter(|_| self.physics) {
            // `Particle.move`: the tick's step, collided from where the particle was.
            particle.position = from;
            particle.bb = super::aabb_at(from, particle.bb_width, particle.bb_height);
            let step = [
                view.position[0] - from[0],
                view.position[1] - from[1],
                view.position[2] - from[2],
            ];
            particle.move_by(level, step);
        } else {
            particle.position = view.position;
            particle.bb = super::aabb_at(view.position, particle.bb_width, particle.bb_height);
            particle.on_ground = false;
        }
        // The declarative range of a mod particle's size (`horizon:behaviour`) and of its colour.
        particle.size = view.size.clamp(0.0, 16.0);
        particle.rgba = view.rgba.map(|c| c.clamp(0.0, 1.0));
        self.state = view.state;
        let frame = (view.frame != self.frame).then_some(view.frame as usize);
        self.frame = view.frame;
        ParticleUpdate {
            frame,
            ..Default::default()
        }
    }
}
impl ParticleController for Provided {
    fn tick(&mut self, particle: &mut Particle, level: &ParticleLevel<'_>) -> ParticleUpdate {
        if !particle.advance_age() {
            return self.leave_behind(particle.position);
        }
        let mut view = self.view(particle);
        self.provider.tick_in_level(&mut view, level);
        self.settle(particle, view, Some(level))
    }
}
/// The client level as a provider's tick reads it (`Particle.level`).
impl mod_api::ParticleLevelReader for ParticleLevel<'_> {
    fn block(&self, [x, y, z]: [i32; 3]) -> String {
        self.facts.get(self.block(x, y, z)).name.to_string()
    }
    fn fluid_state(&self, pos: [i32; 3]) -> Option<mod_api::FluidState> {
        let (fluid, source) = self.fluid_source(pos);
        let facts = self.facts.get(self.block(pos[0], pos[1], pos[2]));
        // `Fluids`' registry order: flowing water 1, water 2, flowing lava 3, lava 4.
        let index = match fluid {
            super::Fluid::Water => 1,
            super::Fluid::Lava => 3,
            super::Fluid::None | super::Fluid::Modded => return None,
        } + usize::from(source);
        Some(mod_api::__private::fluid_state(
            mod_api::__private::world_fluid_key(index)?,
            facts.fluid_level,
            facts.fluid_falling,
            source,
        ))
    }
    fn fluid_height(&self, pos: [i32; 3]) -> f32 {
        self.fluid(pos).1 as f32
    }
    fn can_see_sky(&self, [x, y, z]: [i32; 3]) -> bool {
        let chunk = self.world.chunks.get(&(x >> 4, z >> 4));
        chunk.is_none_or(|c| c.light(x & 15, y, z & 15) >> 4 >= 15)
    }
    fn is_raining(&self) -> bool {
        self.world.weather.rain_level.1 > 0.2
    }
    fn is_raining_at(&self, pos: [i32; 3]) -> bool {
        self.entities.is_some_and(|level| (level.raining_at)(pos))
    }
    fn block_state_string(&self, [x, y, z]: [i32; 3]) -> String {
        let state = self.collision.registry().state(self.block(x, y, z));
        state.map_or_else(|| "minecraft:air".to_owned(), |state| state.serialized())
    }
    fn entity_position(&self, id: u32) -> Option<[f64; 3]> {
        self.entities?.positions.get(&id).copied()
    }
}

impl Provided {
    /// The particle `spawn_on_remove` asks for at `at`, as an update's spawn.
    fn leave_behind(&mut self, at: [f64; 3]) -> ParticleUpdate {
        let mut update = ParticleUpdate::default();
        if let Some(options) = self.spawn_on_remove.take()
            && let Some(convert) = CONVERTER.get()
            && let Some(options) = convert(&options)
        {
            update.spawned.push((options, at, [0.0; 3]));
        }
        update
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::*;
    use mod_api::{ModParticle, ParticleProvider};
    use std::sync::Arc;
    use {
        horizon_core::nbt::Tag,
        horizon_world::{
            DATA_VERSION,
            collision::CachedCollisionRegistry,
            registry::{BlockRegistry, BlockStateId},
        },
    };
    #[derive(Clone, Debug)]
    struct Moving(u32);
    impl ParticleController for Moving {
        fn tick(&mut self, p: &mut Particle, _: &ParticleLevel<'_>) -> ParticleUpdate {
            if p.advance_age() {
                self.0 += 1;
                p.position[0] += f64::from(self.0);
            }
            ParticleUpdate {
                frame: Some(self.0 as usize),
                ..Default::default()
            }
        }
    }
    /// An empty world with no blocks, which a tick reads nothing of.
    pub(in crate::particles) struct Scene {
        world: World,
        facts: BlockFacts,
        collision: BlockCollisionRegistry<'static>,
    }
    impl Scene {
        pub(in crate::particles) fn new() -> Self {
            // Leaked: the collision registry borrows it for as long as the scene lives.
            let registry: &'static BlockRegistry = Box::leak(Box::new(
                BlockRegistry::from_nbt(&Tag::compound([
                    ("DataVersion", Tag::Int(DATA_VERSION)),
                    (
                        "states",
                        Tag::List(vec![Tag::String("minecraft:air".into())]),
                    ),
                    ("defaults", Tag::compound([("minecraft:air", Tag::Int(0))])),
                ]))
                .unwrap(),
            ));
            let cached = CachedCollisionRegistry::from_nbt(
                &Tag::compound([
                    ("DataVersion", Tag::Int(DATA_VERSION)),
                    (
                        "states",
                        Tag::List(vec![Tag::String("minecraft:air".into())]),
                    ),
                    ("shapes", Tag::List(vec![])),
                    ("cached_shapes", Tag::IntArray(vec![-1])),
                ]),
                registry,
            )
            .unwrap();
            let collision = BlockCollisionRegistry::new(std::sync::Arc::new(cached)).unwrap();
            let facts = BlockFacts {
                states: vec![],
                air: BlockStateId(0),
                woods: HashMap::new(),
                sign_texts: HashMap::new(),
            };
            Self {
                world: World::new(BlockStateId(0), 0),
                facts,
                collision,
            }
        }
        pub(in crate::particles) fn level(&self) -> ParticleLevel<'_> {
            ParticleLevel {
                world: &self.world,
                facts: &self.facts,
                collision: &self.collision,
                player: None,
                cached_chunk: std::cell::Cell::new(None),
                entities: None,
            }
        }
    }
    fn engine() -> ParticleEngine {
        let mut e = ParticleEngine::new(
            &ResourceSource::indexed(Default::default()),
            &HashMap::new(),
            &HashSet::new(),
        );
        e.mod_sets.insert(
            "example:orbit".into(),
            ModSet {
                set: 0,
                behaviour: None,
                provider: None,
                group: None,
            },
        );
        e.set_sprites.push(vec![0, 1]);
        e.rects = vec![
            Some(Rect {
                u0: 0.0,
                v0: 0.0,
                u1: 1.0,
                v1: 1.0,
                w: 16,
                h: 16
            });
            2
        ];
        e
    }
    /// A mod particle starts with its options' RGBA (`setColor`, `setAlpha`): a see-through one
    /// keeps that alpha and draws in the blended layer, an opaque one stays as it was.
    #[test]
    fn a_mod_particle_takes_its_options_colour_and_alpha() {
        let mut e = engine();
        let options = |color| ParticleOptions {
            color,
            ..ParticleOptions::named("example:orbit")
        };
        let opaque = e.make(&options([1.0; 4]), [0.0; 3], [0.0; 3], 3).unwrap();
        assert_eq!(opaque.rgba, [1.0; 4]);
        assert!(matches!(opaque.behaviour, Behaviour::Base));
        let mut ambient = e
            .make(&options([0.5, 1.0, 1.0, 0.15]), [0.0; 3], [0.0; 3], 3)
            .unwrap();
        assert_eq!(ambient.rgba, [0.5, 1.0, 1.0, 0.15]);
        ambient.sprite = Sprite::Index(0);
        e.particles.push(ambient);
        let mut vertices = Vec::new();
        e.render(
            DVec3::ZERO,
            glam::Quat::IDENTITY,
            0.0,
            &|_| 0,
            &mut vertices,
        );
        assert_eq!(vertices.len(), 4);
        // 0.15 * 255 = 38; red 0.5 * 255 = 127.
        assert!(vertices.iter().all(|v| v.color >> 24 == 38
            && v.color & 255 == 127
            && v.layer & crate::gfx::TRANSLUCENT_PARTICLE_OVERLAY != 0));
    }
    #[test]
    fn controlled_particle_keeps_owned_motion_sprite_interpolation_and_expiry() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let mut p = e
            .controlled("example:orbit", [0.0; 3], true, Moving(0))
            .unwrap();
        p.lifetime = 2;
        p.rgba[3] = 0.5;
        p.velocity = [99.0; 3]; // no vanilla drift may leak into the custom tick
        let mut copy = p.clone();
        e.tick_particle(&mut p, &level);
        e.tick_particle(&mut p, &level);
        e.tick_particle(&mut copy, &level);
        assert_eq!((p.position, p.previous), ([3.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        assert_eq!(copy.position, [1.0, 0.0, 0.0]); // controller state cloned independently
        assert!(matches!(p.sprite, Sprite::Index(1))); // clamped frame
        p.size = 0.1;
        e.particles.push(p.clone());
        let mut vertices = Vec::new();
        e.render(
            DVec3::ZERO,
            glam::Quat::IDENTITY,
            0.5,
            &|_| 0,
            &mut vertices,
        );
        assert_eq!(vertices.len(), 4);
        assert!(vertices.iter().all(
            |v| v.color >> 24 == 127 && v.layer & crate::gfx::TRANSLUCENT_PARTICLE_OVERLAY != 0
        ));
        e.particles[0].set_visible(false);
        vertices.clear();
        e.render(
            DVec3::ZERO,
            glam::Quat::IDENTITY,
            0.5,
            &|_| 0,
            &mut vertices,
        );
        assert!(vertices.is_empty());
        assert_eq!(e.particles[0].age, 2);
        e.push(copy);
        e.reload(
            &ResourceSource::indexed(Default::default()),
            &HashMap::new(),
            &HashSet::new(),
        );
        assert!(e.pending.is_empty());
        vertices.clear();
        e.render(
            DVec3::ZERO,
            glam::Quat::IDENTITY,
            0.5,
            &|_| 0,
            &mut vertices,
        );
        assert!(vertices.is_empty());
        e.tick_particle(&mut p, &level);
        assert!(p.removed);
        assert_eq!(p.position, [3.0, 0.0, 0.0]);
    }
    /// Counts its ticks, so a test sees which calls a particle's expiry skipped.
    #[derive(Default)]
    struct Probe(std::sync::atomic::AtomicUsize);
    impl ParticleProvider for Probe {
        fn tick(&self, particle: &mut ModParticle) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            particle.position[0] = f64::from(particle.age) * 2.0;
            particle.position[1] = particle.state[0];
            particle.state[0] += 0.5;
            particle.frame = particle.age as u32;
            if particle.age == 3 {
                particle.removed = true;
                particle.position[0] = 999.0;
            }
        }
    }
    struct Broken(fn(&mut ModParticle));
    impl ParticleProvider for Broken {
        fn tick(&self, particle: &mut ModParticle) {
            self.0(particle);
        }
    }
    fn provided(e: &mut ParticleEngine, provider: Arc<dyn ParticleProvider>) -> Particle {
        e.mod_sets.get_mut("example:orbit").unwrap().provider = Some(provider);
        e.make(
            &ParticleOptions::named("example:orbit"),
            [1.0; 3],
            [0.0; 3],
            5,
        )
        .unwrap()
    }
    #[test]
    fn a_providers_particle_moves_changes_frame_and_expires_by_its_tick() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let probe = Arc::new(Probe::default());
        let mut p = provided(&mut e, probe.clone());
        p.lifetime = 20;
        let mut copy = p.clone();
        e.tick_particle(&mut p, &level);
        assert_eq!((p.position, p.previous), ([2.0, 0.0, 1.0], [1.0; 3]));
        e.tick_particle(&mut p, &level);
        assert_eq!((p.position, p.previous), ([4.0, 0.5, 1.0], [2.0, 0.0, 1.0]));
        assert!(matches!(p.sprite, Sprite::Index(1))); // frame 2, clamped to the 2-sprite set
        // State is per particle: the copy starts from zero state, not the original's.
        e.tick_particle(&mut copy, &level);
        assert_eq!(copy.position, [2.0, 0.0, 1.0]);
        // The third tick of `p` removes it before its 20-tick lifetime, and its writes are dropped.
        e.tick_particle(&mut p, &level);
        assert!(p.removed);
        assert_eq!(p.position, [4.0, 0.5, 1.0]);
    }
    #[test]
    fn the_engine_expires_a_providers_particle_at_its_lifetime_without_calling_the_provider() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let probe = Arc::new(Probe::default());
        let mut p = provided(&mut e, probe.clone());
        p.lifetime = 2;
        for _ in 0..2 {
            e.tick_particle(&mut p, &level);
            assert!(!p.removed);
        }
        e.tick_particle(&mut p, &level);
        assert!(p.removed);
        assert_eq!(probe.0.load(std::sync::atomic::Ordering::Relaxed), 2);
    }
    /// A provider that removes its particle in the tick leaves `spawn_on_remove` behind, where the
    /// particle was, as one that runs out of lifetime does; not when the tick's numbers are bad.
    #[test]
    fn a_particle_its_own_tick_removes_leaves_another_behind() {
        super::register_particle_options_converter(|_| {
            Some(ParticleOptions::named("example:orbit"))
        });
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let left = |e: &mut ParticleEngine, tick| {
            let mut p = provided(e, Arc::new(Broken(tick)));
            e.tick_particle(&mut p, &level);
            assert!(p.removed);
            std::mem::take(&mut e.pending).len()
        };
        fn anything() -> mod_api::ParticleOptions {
            let key = mod_api::__private::parts_installation::particle_key(0);
            mod_api::ParticleOptions::simple(key)
        }
        let landing: fn(&mut ModParticle) = |p| {
            p.spawn_on_remove = Some(anything());
            p.removed = true;
        };
        assert_eq!(left(&mut e, landing), 1);
        let broken: fn(&mut ModParticle) = |p| {
            p.spawn_on_remove = Some(anything());
            p.removed = true;
            p.position[0] = f64::NAN;
        };
        assert_eq!(left(&mut e, broken), 0);
    }
    /// Asks for physics on its first tick, then steps down a block a tick and keeps what it was
    /// told in `state`: the flags it saw, and the position it ended at.
    struct Faller;
    impl ParticleProvider for Faller {
        fn tick(&self, particle: &mut ModParticle) {
            particle.state = [
                f64::from(u8::from(particle.physics)),
                f64::from(u8::from(particle.on_ground)),
                0.0,
                0.0,
            ];
            particle.physics = true;
            particle.position[1] -= 1.0;
        }
    }
    #[test]
    fn a_provider_opts_into_physics_and_sees_the_flags_of_the_tick_before() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let mut p = provided(&mut e, Arc::new(Faller));
        p.lifetime = 20;
        // Open air: the collided step is the whole step, and nothing rests on anything.
        e.tick_particle(&mut p, &level);
        assert_eq!(p.position, [1.0, 0.0, 1.0]);
        assert!(!p.on_ground);
        e.tick_particle(&mut p, &level);
        assert_eq!(p.position, [1.0, -1.0, 1.0]);
        assert!(!p.on_ground);
        // The second tick saw `physics` kept from the first, and no ground.
        let Behaviour::Controlled { .. } = p.behaviour else {
            panic!("a provider's particle is controlled");
        };
        let mut again = provided(&mut e, Arc::new(Faller));
        again.lifetime = 20;
        e.tick_particle(&mut again, &level);
        e.tick_particle(&mut again, &level);
        assert_eq!(again.position, [1.0, -1.0, 1.0]);
    }
    /// Copies its spawn's `params` into `state` and tries to change them; lights up a particle
    /// whose first param is 1.
    struct Params;
    impl ParticleProvider for Params {
        fn tick(&self, particle: &mut ModParticle) {
            for (slot, v) in particle.state.iter_mut().zip(&particle.params) {
                *slot = f64::from(*v);
            }
            particle.emissive = particle.params.first() == Some(&2.5);
            particle.params.push(9.0);
        }
    }
    /// A mod's options carry per-spawn numbers (the fields of its `ParticleOptions` subclass),
    /// read by its provider on every tick of that particle; a tick's edit is not kept.
    #[test]
    fn a_provider_reads_the_params_its_particle_spawned_with() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        e.mod_sets.get_mut("example:orbit").unwrap().provider = Some(Arc::new(Params));
        let mut options = ParticleOptions::named("example:orbit");
        options.params = vec![2.5, 1.0];
        let mut p = e.make(&options, [1.0; 3], [0.0; 3], 5).unwrap();
        p.lifetime = 20;
        let mut plain = provided(&mut e, Arc::new(Params));
        plain.lifetime = 20;
        for _ in 0..2 {
            e.tick_particle(&mut p, &level);
            e.tick_particle(&mut plain, &level);
        }
        // The provider's kept `state`, as its controller prints it.
        let state = |p: &Particle| format!("{:?}", p.controller);
        assert!(state(&p).contains("[2.5, 1.0, 0.0, 0.0]"), "{}", state(&p));
        assert!(
            state(&plain).contains("[0.0, 0.0, 0.0, 0.0]"),
            "{}",
            state(&plain)
        );
        // `emissive` is the provider's `getLightColor` choice, kept on the particle.
        assert_eq!(p.light, super::super::Light::FullBright);
        assert_eq!(plain.light, super::super::Light::World);
    }
    #[test]
    fn a_provider_cannot_hand_the_renderer_a_bad_number() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let bad: [fn(&mut ModParticle); 5] = [
            |p| p.position[1] = f64::NAN,
            |p| p.position[0] = f64::INFINITY,
            |p| p.position[2] = 1.0e300,
            |p| p.velocity[0] = f64::NEG_INFINITY,
            |p| p.size = f32::NAN,
        ];
        for tick in bad {
            let mut p = provided(&mut e, Arc::new(Broken(tick)));
            e.tick_particle(&mut p, &level);
            assert!(p.removed);
            assert_eq!(p.position, [1.0; 3]);
        }
        let mut p = provided(
            &mut e,
            Arc::new(Broken(|p| {
                p.size = 1.0e9;
                p.rgba = [2.0, -1.0, 0.5, 9.0];
                p.frame = u32::MAX;
                p.lifetime = i32::MIN;
                p.age = i32::MAX;
            })),
        );
        e.tick_particle(&mut p, &level);
        assert!(!p.removed);
        assert_eq!((p.size, p.rgba), (16.0, [1.0, 0.0, 0.5, 1.0]));
        assert!(matches!(p.sprite, Sprite::Index(1)));
        assert_eq!((p.lifetime, p.age), (i32::MIN, 1)); // the age stays the engine's
        e.tick_particle(&mut p, &level);
        assert!(p.removed);
    }
    #[test]
    fn a_type_resolves_to_its_provider_at_load_and_other_types_stay_declarative() {
        let dir =
            std::env::temp_dir().join(format!("horizon-provider-sets-{}", std::process::id()));
        let particles = dir.join("assets/mymod/particles");
        std::fs::create_dir_all(&particles).unwrap();
        for name in ["orbit", "plain"] {
            std::fs::write(
                particles.join(format!("{name}.json")),
                br#"{"textures":["mymod:one","mymod:two"],"horizon:behaviour":{"lifetime":7,"size":[0.3,0.3]}}"#,
            )
            .unwrap();
        }
        let mut e = engine();
        e.providers
            .insert("mymod:orbit".into(), Arc::new(Probe::default()));
        e.providers
            .insert("mymod:unmatched".into(), Arc::new(Probe::default()));
        e.reload(
            &ResourceSource::directory(dir.clone()),
            &HashMap::new(),
            &HashSet::new(),
        );
        assert!(e.mod_sets["mymod:orbit"].provider.is_some());
        assert!(e.mod_sets["mymod:plain"].provider.is_none());
        assert!(!e.mod_sets.contains_key("mymod:unmatched"));
        let orbit = e
            .make(
                &ParticleOptions::named("mymod:orbit"),
                [0.0; 3],
                [0.25, 0.0, -2.0],
                3,
            )
            .unwrap();
        // The spawn's velocity and the declared values seed it, and its sprite is drawn by frame
        // from the set.
        assert_eq!(orbit.velocity, [0.25, 0.0, -2.0]);
        assert!(orbit.controller.is_some());
        assert_eq!((orbit.lifetime, orbit.size), (7, 0.3));
        assert_eq!(orbit.set, Some(e.mod_sets["mymod:orbit"].set));
        let plain = e
            .make(
                &ParticleOptions::named("mymod:plain"),
                [0.0; 3],
                [0.0; 3],
                3,
            )
            .unwrap();
        assert!(plain.controller.is_none());
        assert!(matches!(plain.behaviour, Behaviour::Mod { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn controlled_spawn_respects_distance_settings_and_declared_sprite_sets() {
        let mut e = engine();
        assert!(
            e.controlled("example:missing", [0.0; 3], true, Moving(0))
                .is_none()
        );
        assert!(
            e.controlled("example:orbit", [33.0, 0.0, 0.0], true, Moving(0))
                .is_none()
        );
        assert!(
            e.controlled("example:orbit", [f64::NAN, 0.0, 0.0], true, Moving(0))
                .is_none()
        );
        assert!(
            e.controlled("example:orbit", [32.0, 0.0, 0.0], true, Moving(0))
                .is_some()
        );
        e.particle_level = 2;
        assert!(
            e.controlled("example:orbit", [0.0; 3], true, Moving(0))
                .is_none()
        );
    }
    /// A ring as large as its spawn says, flat and see-through from the first frame it is drawn.
    struct Ring;
    impl ParticleProvider for Ring {
        fn created(&self, particle: &mut ModParticle) {
            assert_eq!(particle.age, 0);
            particle.removed = particle.params.is_empty();
            particle.size = particle.params.first().copied().unwrap_or(0.0);
            particle.position[1] += 0.5;
            particle.physics = true;
            particle.frame = 1;
            particle.state[0] = 7.0;
        }
        fn tick(&self, particle: &mut ModParticle) {
            particle.size += particle.state[0] as f32;
        }
    }
    #[test]
    fn a_provider_sets_its_particle_up_before_it_is_drawn() {
        let mut e = engine();
        e.mod_sets.get_mut("example:orbit").unwrap().provider = Some(Arc::new(Ring));
        let mut options = ParticleOptions::named("example:orbit");
        assert!(e.make(&options, [1.0; 3], [0.0; 3], 5).is_none());
        options.params = vec![3.0];
        let mut p = e.make(&options, [1.0; 3], [0.0; 3], 5).unwrap();
        assert_eq!((p.size, p.age), (3.0, 0));
        assert_eq!((p.position, p.previous), ([1.0, 1.5, 1.0], [1.0, 1.5, 1.0]));
        assert!(matches!(p.sprite, Sprite::Index(1)));
        p.lifetime = 20;
        e.tick_particle(&mut p, &Scene::new().level());
        assert_eq!((p.size, p.age), (10.0, 1));
    }
    /// `BubbleParticle`'s `setSize(0.02F, 0.02F)` and a leaf's spin (`oRoll = roll; roll += 0.3`).
    struct Spinner;
    impl ParticleProvider for Spinner {
        fn tick(&self, particle: &mut ModParticle) {
            particle.state[0] = f64::from(particle.bbox[0]);
            particle.state[1] = f64::from(particle.previous_roll);
            particle.bbox = [0.02, 0.02];
            particle.roll += 0.3;
        }
    }
    #[test]
    fn a_provider_sizes_its_box_and_rolls_its_quad() {
        let scene = Scene::new();
        let level = scene.level();
        let mut e = engine();
        let mut p = provided(&mut e, Arc::new(Spinner));
        p.lifetime = 20;
        e.tick_particle(&mut p, &level);
        assert_eq!((p.bb_width, p.bb_height), (0.02, 0.02));
        assert_eq!((p.o_roll, p.roll), (0.0, 0.3));
        // The box stands on the position, as `setSize` keeps it.
        assert_eq!(p.bb, super::super::aabb_at(p.position, 0.02, 0.02));
        e.tick_particle(&mut p, &level);
        assert_eq!((p.o_roll, p.roll), (0.3, 0.6));
        // The tick saw vanilla's 0.2 box the first time, then its own; `oRoll` was set before it.
        let state = format!("{:?}", p.controller);
        assert!(
            state.contains("[0.019999999552965164, 0.30000001192092896"),
            "{state}"
        );
    }
    /// Reads the level where its particle is and keeps the answers in `state`.
    struct Reader;
    impl ParticleProvider for Reader {
        fn tick_in_level(
            &self,
            particle: &mut ModParticle,
            level: &dyn mod_api::ParticleLevelReader,
        ) {
            let pos = particle.position.map(|c| c.floor() as i32);
            let above = [pos[0], pos[1] + 1, pos[2]];
            particle.state = [
                f64::from(u8::from(level.block(above) == "minecraft:stone")),
                f64::from(level.fluid_height(pos)),
                f64::from(u8::from(level.can_see_sky([1000, 64, 1000]))),
                f64::from(u8::from(level.is_raining())),
            ];
        }
    }
    /// Lies flat, a quarter turned in its own plane and mirrored left to right, on its first tick.
    struct Lying;
    impl ParticleProvider for Lying {
        fn tick(&self, particle: &mut ModParticle) {
            if particle.age == 1 {
                let half = std::f32::consts::FRAC_1_SQRT_2;
                particle.rotation = Some([-half, 0.0, 0.0, half]);
                particle.flip = [true, false];
            }
        }
    }
    /// A leaf on the ground: its quad stays level with its corners a `size` from its middle,
    /// whatever way the camera looks, and shows its sprite's right side at the left.
    #[test]
    fn a_providers_rotation_lays_the_quad_flat_and_flips_its_sprite() {
        let scene = Scene::new();
        let mut e = engine();
        let mut p = provided(&mut e, Arc::new(Lying));
        p.lifetime = 20;
        p.size = 0.25;
        let faced = p.uv;
        for _ in 0..2 {
            e.tick_particle(&mut p, &scene.level());
        }
        assert_eq!(faced, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(p.uv, [1.0, 0.0, 0.0, 1.0]);
        for camera in [glam::Quat::IDENTITY, glam::Quat::from_rotation_y(1.0)] {
            let turn = super::super::particle_rotation(&p, glam::Vec3::ONE, 0.5, camera);
            let corner = turn * glam::Vec3::new(0.25, 0.25, 0.0);
            let flat = glam::Vec3::new(0.25, 0.0, -0.25);
            assert!((corner - flat).length() < 1e-6, "{corner}");
        }
    }
    /// Follows the entity whose id its spawn carried, one block over its feet, and goes with it.
    struct Follower;
    impl ParticleProvider for Follower {
        fn tick_in_level(
            &self,
            particle: &mut ModParticle,
            level: &dyn mod_api::ParticleLevelReader,
        ) {
            match level.entity_position(particle.params[0] as u32) {
                Some([x, y, z]) => particle.position = [x, y + 1.0, z],
                None => particle.removed = true,
            }
        }
    }
    /// `level.getEntity(id)` inside a provider's tick, as `TrackingEmitter` follows its entity.
    #[test]
    fn a_providers_tick_follows_an_entity_until_it_is_gone() {
        let scene = Scene::new();
        let mut e = engine();
        let mut p = provided(&mut e, Arc::new(Follower));
        p.controller = Some(Box::new(super::Provided::new(
            Arc::new(Follower),
            0,
            vec![7.0],
        )));
        p.lifetime = 20;
        let mut tick = |at: Option<[f64; 3]>| {
            let entities = super::super::ProvidersLevel {
                positions: at.map(|at| (7, at)).into_iter().collect(),
                raining_at: &|pos| pos == [1, 2, 3],
            };
            let level = ParticleLevel {
                entities: Some(&entities),
                ..scene.level()
            };
            use mod_api::ParticleLevelReader;
            assert!(level.is_raining_at([1, 2, 3]) && !level.is_raining_at([1, 2, 4]));
            e.tick_particle(&mut p, &level);
            (p.position, p.removed)
        };
        let followed = tick(Some([4.0, 64.0, -3.0]));
        assert_eq!(followed, ([4.0, 65.0, -3.0], false));
        let followed = tick(Some([5.0, 60.0, -3.0]));
        assert_eq!(followed, ([5.0, 61.0, -3.0], false));
        assert!(tick(None).1);
    }
    /// A provider's tick reads the client level: `BubbleParticle.tick`'s block above and fluid,
    /// `FallingLeafParticle.tick`'s sky and rain.
    #[test]
    #[ignore = "daily"]
    fn a_providers_tick_reads_the_blocks_fluids_sky_and_rain_of_the_level() {
        let root = std::path::PathBuf::from(
            std::env::var_os("HORIZON_TEST_RESOURCES").expect("HORIZON_TEST_RESOURCES"),
        );
        let assets = crate::assets::Assets::load(&root).unwrap();
        let registry = assets.registry;
        let facts = BlockFacts::load(&root, registry).unwrap();
        let state = |name: &str| registry.default_state(name).unwrap();
        let mut world = World::new(state("minecraft:air"), 0);
        world
            .chunks
            .insert((0, 0), Arc::new(crate::chunk::Chunk::empty(0, 0)));
        world.set(1, 64, 1, state("minecraft:water")).unwrap();
        world.set(1, 65, 1, state("minecraft:stone")).unwrap();
        world.set(3, 64, 3, state("minecraft:water")).unwrap();
        world.set(3, 65, 3, state("minecraft:water")).unwrap();
        world.weather.rain_level = (0.0, 0.25);
        let scene = Scene::new();
        let level = ParticleLevel {
            world: &world,
            facts: &facts,
            collision: &scene.collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
            entities: None,
        };
        use mod_api::ParticleLevelReader;
        let reader: &dyn ParticleLevelReader = &level;
        assert_eq!(reader.block([1, 65, 1]), "minecraft:stone");
        assert_eq!(reader.block([1, 66, 1]), "minecraft:air");
        assert_eq!(reader.block([500, 64, 500]), "minecraft:air");
        // A source under air stands 8/9 high; under water it is full.
        assert_eq!(reader.fluid_height([1, 64, 1]), 8.0 / 9.0);
        assert_eq!(reader.fluid_height([3, 64, 3]), 1.0);
        assert_eq!(reader.fluid_height([2, 64, 2]), 0.0);
        assert!(reader.is_raining());
        let mut e = engine();
        let mut p = provided(&mut e, Arc::new(Reader));
        p.position = [1.5, 64.2, 1.5];
        p.lifetime = 20;
        e.tick_particle(&mut p, &level);
        let state = format!("{:?}", p.controller);
        assert!(
            state.contains("[1.0, 0.8888888955116272, 1.0, 1.0]"),
            "{state}"
        );
        // `getRainLevel(1) > 0.2`: the level now, not the tick before.
        world.weather.rain_level = (0.25, 0.2);
        let level = ParticleLevel {
            world: &world,
            facts: &facts,
            collision: &scene.collision,
            player: None,
            cached_chunk: std::cell::Cell::new(None),
            entities: None,
        };
        assert!(!ParticleLevelReader::is_raining(&level));
    }
}
