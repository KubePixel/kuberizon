//! The `entity_solid` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether the general entity `entity` of type `kind` stops what walks into it
    /// (`Entity.canBeCollidedWith`; `Registrar::declare_general_entity`): `solid` arrives false,
    /// vanilla's answer. Set it to true and its box stops players, boats, dropped items, primed TNT and
    /// falling blocks, as a boat's does; mobs and projectiles still pass. The player's own client moves
    /// the player, so it is asked on both sides, of the `EntityPart`s of the type, on every move: answer
    /// quickly, and alike on both.
    #[hook(
        side = "both",
        contract = "listen",
        host = "read",
        scope = "entity",
        key = "kind",
        neoforge = "none (vanilla Entity.canBeCollidedWith)"
    )]
    fn entity_solid();
}
