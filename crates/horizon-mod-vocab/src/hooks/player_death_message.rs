//! The `player_death_message` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// `ServerPlayer.die` with `show_death_messages` on, once the player's death message is built
    /// and before anyone is sent it: `message` holds it. Replace it, or set it to `None` to send
    /// it to nobody (the all-players broadcast and the team-only sends alike), as a mod that
    /// turns vanilla's announcement off and sends its own does. Who gets a kept or replaced
    /// message still follows the player's team (`deathMessageVisibility`), and a message for
    /// everyone still passes `broadcast_message`. The dying player's death screen keeps the
    /// original. Every mod is asked in order, in the tick of the death, with the server host, so
    /// a mod can send messages of its own there. `player` is the dying player's UUID. Server-side.
    #[hook(
        side = "server",
        contract = "collect",
        out = "message",
        neoforge = "none (vanilla ServerPlayer.die death message; Fabric mods redirect its showDeathMessages)"
    )]
    fn player_death_message();
}
