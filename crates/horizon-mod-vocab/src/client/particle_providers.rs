//! Code-defined particle providers, as a client mod registers them in `register_particle_providers`
//! (NeoForge's `RegisterParticleProvidersEvent` and `ParticleProvider`).
//!
//! A provider owns one of the mod's own particle types, named as `ParticleOptions::named` names it
//! (`mymod:spark`). The particle is built as a declarative one is (the sprite set and the
//! `horizon:behaviour` of `assets/<namespace>/particles/<path>.json` give its spawn values) and the
//! provider then moves it every tick. The game resolves a type's provider once, when the particle
//! sprite sets load, so a tick goes to the provider that owns the particle and to no other.
use std::{collections::BTreeMap, sync::Arc};

/// One particle of a provider's type, as its tick reads and writes it: the fields of vanilla's
/// `Particle` a `tick` moves. Plain numbers, so a tick allocates nothing, and one value for
/// native and wasm mods alike.
#[derive(Clone, Debug, PartialEq)]
// exhaustive: the game builds it for each tick and a mod only edits its fields
#[derive(horizon_mod_api_macros::Wire)]
pub struct ModParticle {
    /// `Particle.x/y/z`: the position now. A tick moves the particle by writing it.
    pub position: [f64; 3],
    /// `Particle.xo/yo/zo`: where it was a tick ago, which a frame interpolates from. The game
    /// sets it to `position` before each tick; a tick that teleports the particle sets it too.
    pub previous: [f64; 3],
    /// `Particle.xd/yd/zd`: the velocity the spawn gave it (the declared one, or the spawn
    /// call's). The game applies no vanilla motion to a provider's particle, so a tick moves
    /// `position` by it, or not.
    pub velocity: [f64; 3],
    /// `Particle.age`, the ticks this particle has run: 1 on its first tick. The game advances it
    /// before each tick.
    pub age: i32,
    /// `Particle.lifetime`: the particle expires on the tick after `age` reaches it. A tick may
    /// change it.
    pub lifetime: i32,
    /// `SingleQuadParticle.quadSize`: the billboard's half-width in blocks.
    pub size: f32,
    /// `Particle.rCol/gCol/bCol/alpha`, each 0 to 1.
    pub rgba: [f32; 4],
    /// The sprite drawn, an index in the sprite set `particles/<path>.json` lists (the last one
    /// when it is past the list).
    pub frame: u32,
    /// `Particle.remove()`: set it to expire the particle before its lifetime is up.
    pub removed: bool,
    /// Four numbers that stay with this particle from one tick to the next, zero when it
    /// spawns.
    pub state: [f64; 4],
    /// `Particle.hasPhysics`: false when it spawns (a tick's `position` is free, as before).
    /// Set it to true and the game collides each move the tick makes (`position` less where the
    /// particle was) with block collision shapes, as `Particle.move` does: the move stops at a
    /// block, the blocked velocity components are zeroed, and `on_ground` follows. Kept from one
    /// tick to the next.
    pub physics: bool,
    /// `Particle.onGround`: the last collided move was blocked going down, so the particle rests
    /// on a block. Always false without `physics`. Written by the game; a tick's edit is ignored.
    pub on_ground: bool,
    /// What `DripParticle`'s landing and hanging stages leave behind (`level.addParticle(...)` in
    /// `preMoveUpdate`/`postMoveUpdate` before `remove()`): a particle of these options is added
    /// at this particle's last position, with no velocity, when it expires, whether by running out
    /// of its lifetime or by `removed`. Not added when the tick's numbers were not finite or left the
    /// world. Kept from one tick to the next; None spawns nothing.
    pub spawn_on_remove: Option<crate::ParticleOptions>,
    /// The `params` of the options that spawned this particle (`ParticleOptions::with_params`):
    /// the per-spawn fields of a mod's own options, the same every tick. A tick's edit is
    /// ignored.
    pub params: Vec<f32>,
    /// `getLightColor` returning 15728880: drawn at full brightness whatever the world's light,
    /// as an explosion's emissive fireball. Starts as the type's `emissive` declaration (false
    /// without one); a tick's change is kept.
    pub emissive: bool,
    /// `Particle.bbWidth/bbHeight`, as `setSize(width, height)` sets them: the box `physics`
    /// collides, in blocks, centred on `position` and standing on it. Vanilla's 0.2 x 0.2 when it
    /// spawns; a tick's change is kept (`BubbleParticle`'s `setSize(0.02F, 0.02F)`), from 0 to 16.
    pub bbox: [f32; 2],
    /// `SingleQuadParticle.roll`: the quad's turn about the axis toward the camera, in radians,
    /// a positive turn counter-clockwise on the screen. 0 when it spawns; kept from one tick to the
    /// next.
    pub roll: f32,
    /// `SingleQuadParticle.oRoll`: the roll a frame interpolates from, toward `roll`. The game sets
    /// it to `roll` before each tick, as vanilla particles do first thing in `tick`.
    pub previous_roll: f32,
    /// The rotation (a quaternion, `[x, y, z, w]`) that turns the quad out of the plane facing south
    /// in place of facing the camera (what a vanilla particle's own `extract` gives to
    /// `extractRotatedQuad`): `[-0.70710677, 0.0, 0.0, 0.70710677]` lays it flat, facing up.
    /// `roll` turns it in its own plane. It shows from both sides. None, as it spawns, is the
    /// orientation its type declares; back to None faces the camera. Kept from one tick to the
    /// next, not interpolated between them.
    pub rotation: Option<[f32; 4]>,
    /// Whether the sprite is mirrored left to right and top to bottom (`getU0`/`getU1` and
    /// `getV0`/`getV1` swapped). False when it spawns; kept from one tick to the next.
    pub flip: [bool; 2],
}

/// What a provider's tick reads of the client level its particle is in: the `ClientLevel` calls a
/// vanilla `Particle.tick` makes. A position in a chunk the client has not loaded reads as air, no
/// fluid and an open sky.
pub trait ParticleLevelReader {
    /// `level.getBlockState(pos).getBlock()`: the block's id at `pos` (`minecraft:air`).
    fn block(&self, pos: [i32; 3]) -> String;
    /// `level.getFluidState(pos)`: the fluid at `pos`, None where there is none. Water and lava
    /// only: a mod's fluid reads as None.
    fn fluid_state(&self, pos: [i32; 3]) -> Option<crate::FluidState>;
    /// `FluidState.getHeight(level, pos)`: 0 without fluid, 1 under the same fluid, else its
    /// amount / 9.
    fn fluid_height(&self, pos: [i32; 3]) -> f32;
    /// `level.canSeeSky(pos)`: the sky light stored at `pos` is 15.
    fn can_see_sky(&self, pos: [i32; 3]) -> bool;
    /// `level.isRaining()`: the client's rain level is above 0.2.
    fn is_raining(&self) -> bool;
    /// `level.isRainingAt(pos)`: it rains, `pos` sees the sky with nothing that stops motion above
    /// it, and its biome has rain there and not snow.
    fn is_raining_at(&self, pos: [i32; 3]) -> bool;
    /// `level.getBlockState(pos).toString()` as a command takes it: the block's id, then its
    /// properties by name, `minecraft:water_cauldron[level=2]`.
    fn block_state_string(&self, pos: [i32; 3]) -> String;
    /// `level.getEntity(id).position()`: the feet of the entity with this network id
    /// (`EntityRef::id`) in this tick, for a particle that follows it: pass the id through the
    /// spawn's `params` or keep it in [`ModParticle::state`]. The local player too. None once the
    /// client has no such entity.
    fn entity_position(&self, id: u32) -> Option<[f64; 3]>;
}

/// A mod's particle provider: NeoForge's `ParticleProvider`, held by the game for every particle
/// of its type. Particles of a type share one provider, so per-particle data lives in
/// [`ModParticle::state`], not in the provider.
///
/// A tick has no `Host`: the engine ticks particles inside the render crate, which reaches no
/// gameplay. It reads the client level through [`ParticleProvider::tick_in_level`].
pub trait ParticleProvider: Send + Sync + 'static {
    /// What the constructor of a vanilla `Particle` sets (`setSize`, `setColor`, `quadSize`, the
    /// sprite): called once when `particle` is made, before it is first drawn, with `age` 0, its
    /// declared values and its `params`. What it writes is kept as a tick's is, but the move of
    /// `position` is not collided and `previous` follows it; `removed` makes no particle. Without
    /// it the particle is drawn with its declared values until its first tick.
    fn created(&self, particle: &mut ModParticle) {
        let _ = particle;
    }
    /// `Particle.tick`: advance `particle` by one tick. The game has set `previous` and `age`
    /// already and expires the particle once `age` passes `lifetime`; the tick sets `position`,
    /// `frame`, `size`, `rgba`, `lifetime` and `removed`. A number that is not finite expires the
    /// particle. Not called when the provider answers `tick_in_level`.
    fn tick(&self, particle: &mut ModParticle) {
        let _ = particle;
    }
    /// `Particle.tick` with the client level the particle is in (`this.level`): what the game
    /// calls on the client every tick of the particle, on the thread that ticks particles. Answer
    /// it in place of `tick` to read blocks, fluids, the sky or the rain at the particle; by
    /// default it calls `tick`.
    fn tick_in_level(&self, particle: &mut ModParticle, level: &dyn ParticleLevelReader) {
        let _ = level;
        self.tick(particle)
    }
}

/// The particle provider registry `register_particle_providers` hands out: NeoForge's
/// `RegisterParticleProvidersEvent`.
pub trait ParticleProviders {
    /// `registerSpriteSet(type, provider)`: `provider` moves every particle of the type `name`
    /// (`mymod:spark`), whose sprite set is `assets/mymod/particles/spark.json`. A later
    /// registration for a name replaces the earlier one. A name no sprite set matches is logged
    /// and its particles draw nothing, as any `named` type without its sprite set does.
    fn register(&mut self, name: String, provider: Arc<dyn ParticleProvider>);
}

// no wire: process-local listener or callback storage; trait objects are invoked through host dispatch, not serialized.
/// The game's [`ParticleProviders`]: the registrations by name.
#[derive(Default)]
// exhaustive: its field is private; the game builds it
pub struct ParticleProviderRegistry {
    providers: BTreeMap<String, Arc<dyn ParticleProvider>>,
}

impl ParticleProviders for ParticleProviderRegistry {
    fn register(&mut self, name: String, provider: Arc<dyn ParticleProvider>) {
        self.providers.insert(name, provider);
    }
}

impl ParticleProviderRegistry {
    /// Each type's provider, the last registration for a name winning.
    pub fn into_providers(self) -> BTreeMap<String, Arc<dyn ParticleProvider>> {
        self.providers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Drift(f64);
    impl ParticleProvider for Drift {
        fn tick(&self, particle: &mut ModParticle) {
            particle.position[0] += self.0;
        }
    }

    fn particle() -> ModParticle {
        ModParticle {
            position: [0.0; 3],
            previous: [0.0; 3],
            velocity: [0.0; 3],
            age: 1,
            lifetime: 20,
            size: 0.1,
            rgba: [1.0; 4],
            frame: 0,
            removed: false,
            state: [0.0; 4],
            physics: false,
            on_ground: false,
            spawn_on_remove: None,
            params: Vec::new(),
            emissive: false,
            bbox: [0.2; 2],
            roll: 0.0,
            previous_roll: 0.0,
            rotation: None,
            flip: [false; 2],
        }
    }

    #[test]
    fn a_later_registration_for_a_name_replaces_the_earlier_one() {
        let mut registry = ParticleProviderRegistry::default();
        registry.register("mymod:a".into(), Arc::new(Drift(1.0)));
        registry.register("mymod:b".into(), Arc::new(Drift(2.0)));
        registry.register("mymod:a".into(), Arc::new(Drift(3.0)));
        let providers = registry.into_providers();
        assert_eq!(providers.len(), 2);
        let (mut a, mut b) = (particle(), particle());
        providers["mymod:a"].tick(&mut a);
        providers["mymod:b"].tick(&mut b);
        assert_eq!((a.position[0], b.position[0]), (3.0, 2.0));
    }
}
