//! The `client_explosion` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The client is about to draw an explosion (vanilla's `ClientPacketListener.handleExplosion`,
    /// which Fabric mods such as Explosive Enhancement patch with Mixin): `center` and `radius`
    /// are the blast's, `particle` the registry id of the centre particle the server chose
    /// (`minecraft:explosion` for a small blast, `minecraft:explosion_emitter` for a large one,
    /// `minecraft:gust_emitter_small`/`_large` for a wind charge, or a mod's), and `block_count`
    /// how many blocks it destroyed (0 for one that keeps blocks). Told after the blast sound and
    /// before the centre particle and the block debris (`ClientLevel.trackExplosionEffects`). Set
    /// `vanilla_centre_particle` false and the centre particle is not added; set
    /// `vanilla_block_particles` false and no debris is thrown for it. A mod draws its own effect
    /// through the host (`ClientHost::add_particle`). The sound and the player's knockback are
    /// unchanged. On a server's client told for each explosion packet; in a world the window
    /// runs itself, for each explosion it draws as its own client. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        cancellable = false,
        neoforge = "none (vanilla ClientPacketListener.handleExplosion; NeoForge adds no event for it)"
    )]
    fn client_explosion();
}
