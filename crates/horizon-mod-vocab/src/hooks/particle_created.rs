//! The `particle_created` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A particle was just made (vanilla's `ParticleEngine.createParticle`, the `makeParticle` that
    /// Fabric mods such as Polytone and Particle Effects patch with Mixin): `particle` is its
    /// registry id (`minecraft:flame`, or a mod type's own name), `position` and `velocity` what it
    /// was asked for. `color` (RGBA, 0 to 1) and `size` (the quad's half-size, vanilla's
    /// `quadSize`: multiply it to scale the particle) start as the particle's own, after a resource
    /// pack's Polytone particle modifiers; change them to recolour or rescale it, or cancel it
    /// (return `Flow::Cancel`) and it is not added. Asked for every particle
    /// `ClientLevel.addParticle` makes through a provider (block, fluid, entity, weather and server
    /// particles), after the 32-block and Particles-option checks and after the provider drew its
    /// randoms, so a cancel keeps the game's random order. Not asked for firework starters, elder
    /// guardian apparitions, the client's own vibration signals or particles a mod's code pushes
    /// itself. It runs inside the particle engine with no `Host`: keep it cheap. Client-side.
    ///
    /// Version 2: set `replacement` to a particle id (`minecraft:flame`, a vanilla type with its
    /// default options, or a mod type's own name) and that particle is made instead, at once, at
    /// the same `position` with the same `velocity`, as a mod wrapping `createParticle` makes its
    /// own in place. It is made from options carrying `color`: a mod type starts with that RGBA
    /// (its alpha drawn blended), a vanilla type uses it where its options have a colour (dust,
    /// entity effects). Its size is its own. The replacement is not asked about again, and an id
    /// no provider makes draws nothing.
    ///
    /// Version 3: `source` names the vanilla caller that added the particle, as a mod wrapping
    /// that caller knows it: `area_effect_cloud` (`AreaEffectCloud.clientTick`), `arrow`
    /// (`Arrow.makeParticle`), `tick_effects` (`LivingEntity.tickEffects`' swirls),
    /// `level_event:2002` or `level_event:2007` (`LevelEventHandler`'s potion splash, its crumbs
    /// included); every other caller gives `unknown`. `source_entity` is the cloud's, arrow's or
    /// living entity's id for the first three, None otherwise.
    ///
    /// Version 4: `source_data` is the level event's data for `level_event:2002` and
    /// `level_event:2007`: the splashed potion's colour, `0xRRGGBB`, before vanilla darkens each
    /// of the hundred effect particles by its own random 0.75 to 1 (`color` is that darkened
    /// one); None for every other source.
    ///
    /// Version 5: `source` is `abstract_arrow`, with the arrow's id as `source_entity`, for what
    /// `AbstractArrow.tick` adds behind a flying arrow: a critical one's four `minecraft:crit` a
    /// tick (a player's critical hit makes the same particle as `unknown`), and the bubbles under
    /// water.
    ///
    /// Version 6: `serial` is this particle's own number, never used again while the game runs,
    /// for a mod that keeps something about a particle (a Mixin's `@Unique` field on
    /// `Particle`): `particles_tick_post` gives it back for every live particle. A
    /// `replacement` takes the number of the particle it replaces.
    #[hook(
        side = "client",
        contract = "cancel",
        version = 6,
        out = "cancel",
        target = "horizon_client_render::particles::hooks::native_particle_created",
        neoforge = "none (vanilla ParticleEngine.createParticle; NeoForge adds no event for it)"
    )]
    fn particle_created(
        particle: &str,
        position: [f64; 3],
        velocity: [f64; 3],
        color: &mut [f32; 4],
        size: &mut f32,
        replacement: &mut Option<String>,
        source: &str,
        source_entity: Option<i32>,
        source_data: Option<i32>,
        serial: u64,
        cancel: &mut bool,
    );
}
