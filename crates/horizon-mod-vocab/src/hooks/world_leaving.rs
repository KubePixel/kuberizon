//! The `world_leaving` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The player leaves the world or server on purpose, and nothing of it is gone yet
    /// (`Minecraft.disconnectFromWorld`): Save and Quit or Disconnect, or `quit` for the window's
    /// close button or Quit Game. Write `hold` to stay a little longer, to take a last picture for
    /// example: the game goes on drawing the world and asks again about once a frame until no mod
    /// holds it, for 5 seconds at most. A kick, a lost connection and a server that stops do not ask:
    /// the world is gone by then. Nor do a replay that takes the world's place and a stop the system
    /// asks for. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla Minecraft.disconnectFromWorld)"
    )]
    fn world_leaving(quit: bool, hold: &mut bool);
}
