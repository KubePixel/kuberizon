//! The `entity_water_splash` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// An entity `entity` of type `kind` splashed into water on this client
    /// (`Entity.doWaterSplashEffect`, where the bubble and splash particles play): the window's
    /// own player from its motion tick, every other player and mob, boats, dropped items and
    /// arrows from the client's tick of their copy. `position` and `velocity` are the entity's at the splash. Set `canceled` to keep
    /// vanilla's particles from being drawn (and, for the window's own player, its splash sound
    /// from playing), e.g. to draw the mod's own through `ClientHost`. Neither NeoForge nor
    /// Fabric has an event here; Fabric mods (Particular, Wakes) mixin into
    /// `Entity.doWaterSplashEffect`. The splashes of rockets, tridents, thrown items,
    /// minecarts and primed TNT are not drawn on a client yet, so they are not asked. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "none (vanilla Entity.doWaterSplashEffect)",
        cancellable = true
    )]
    fn entity_water_splash();
}
