//! The `client_level_event` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client is about to play level event `kind` at `pos` with `data`
    /// (`ClientLevel.levelEvent` reaching `LevelEventHandler.levelEvent`; `LevelEvent` lists the
    /// ids): 2013 is a mace's smash attack (`ParticleUtils.spawnSmashAttackParticles`, `data` the
    /// fall-damage-scaled particle count, 750 at most), 2001 a block broken by someone else
    /// (`data` its state id), 1009 a fire put out, and so on. Cancel (return `Flow::Cancel`) and
    /// the client plays nothing for it, neither particles nor sound; a mod can draw its own
    /// effect through the host instead. Told for each event the client receives from its server
    /// (`ClientboundLevelEventPacket`), and for the ones it plays itself (its own block-breaking
    /// crack, a brush finishing), in a world the window runs too; not for global events (a wither
    /// spawning, the end portal opening, `ClientLevel.globalLevelEvent`). Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla ClientLevel.levelEvent / LevelEventHandler.levelEvent; NeoForge adds no event for it)"
    )]
    fn client_level_event();
}
