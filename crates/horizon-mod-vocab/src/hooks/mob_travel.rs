//! The `mob_travel` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A mob is about to travel (the head of vanilla's `LivingEntity.travel`, which a mob's own
    /// travel override reaches too): `input` is the movement it asks for this tick (strafe, up,
    /// forward, the `xxa`/`yya`/`zza` its AI set), which a listener may rewrite; zero it and the
    /// mob still falls, slows on its block's friction and is pushed, but walks nowhere. Set
    /// `cancel` and the mob doesn't travel at all this tick: no move, no gravity, no friction, its
    /// velocity kept as it was. `velocity` is the mob's motion (`getDeltaMovement`, blocks a
    /// tick) as it stands before the travel, which a listener may rewrite too (`setDeltaMovement`):
    /// the travel goes on from what it is set to, or keeps it when cancelled. RideTogether keeps
    /// an unridden saddled horse waiting where it was left this way: input zeroed and horizontal
    /// velocity zeroed every tick, so a push stops at once while gravity still pulls it down.
    /// Not told for a mob its rider's client moves (`travelRidden`) or for players.
    /// Told only while a mod listens; it runs inside the mob's tick, so the game is read-only
    /// there and `mob` resolves through the tick's own view as in `mob_despawn` (read its
    /// equipment, passengers or kind through the host). Server-side.
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        host = "read",
        target = "horizon_client::game::native_hooks::mob_travel::NativeHookHost<'_>::native_mob_travel",
        cancellable = true,
        neoforge = "none (vanilla LivingEntity.travel; NeoForge adds no event for it)"
    )]
    fn mob_travel();
}
