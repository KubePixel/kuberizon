//! The `particle_material` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A particle that carries a block or an item was just made (`BlockParticleOption`,
    /// `ItemParticleOption` in `ParticleEngine.createParticle`): `particle` is its registry id
    /// (`minecraft:block`, `minecraft:dust_pillar`, `minecraft:item`...), `material` the id of the
    /// block or item (`minecraft:sand`), `position` and `velocity` what it was asked for. Set
    /// `replacement` to a particle id and that one is made instead, as `particle_created`'s
    /// `replacement` does; return `Flow::Cancel` and none is. Asked before `particle_created`,
    /// which is not asked about a particle this hook replaced or cancelled. Not asked for the
    /// crumbs of a block being mined or broken: those are `add_hit_effects`' and
    /// `add_destroy_effects`'. It runs inside the particle engine with no `Host`: keep it cheap.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        target = "horizon_client_render::particles::hooks::native_particle_material",
        neoforge = "none (vanilla ParticleEngine.createParticle; NeoForge adds no event for it)"
    )]
    fn particle_material(
        particle: &str,
        material: &str,
        position: [f64; 3],
        velocity: [f64; 3],
        replacement: &mut Option<String>,
        cancel: &mut bool,
    );
}
