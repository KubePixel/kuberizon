//! The `particles_tick_post` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The end of the client's particle tick (`ParticleEngine.tick` TAIL): every live particle
    /// after this tick's moves, as `(type id, position, age)` in `particles`, the engine's own
    /// first and then each registered group's. Push an index of `particles` to `remove` to take
    /// that particle out before the next frame (`Particle.remove`), as a culling or limit mod
    /// does; several mods' removals add up. Emitters and pickup animations are not listed. A
    /// mod's own particle type reports the vanilla type it is drawn as. Client-side, once a client
    /// tick while a world is shown; the list is built only while a mod listens.
    ///
    /// Version 2: `looks` has, at the same index as `particles`, each one's `particle_created`
    /// `serial` (0 for a particle made without that hook, such as a firework's sparks), its
    /// position before this tick's move (to draw at between ticks) and its colour now (RGBA, 0
    /// to 1).
    #[hook(
        side = "client",
        contract = "collect",
        version = 2,
        out = "remove",
        neoforge = "none (vanilla ParticleEngine.tick; NeoForge adds no event)"
    )]
    fn particles_tick_post();
}
