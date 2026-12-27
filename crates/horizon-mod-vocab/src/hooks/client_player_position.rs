//! The `client_player_position` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The server put this window's player somewhere (`ClientPacketListener.handleMovePlayer`): `/tp`,
    /// a pearl, a portal, a join or a refused move. The player already stands at `position` and looks
    /// at `yaw` and `pitch`, in degrees. `relative_yaw` and `relative_pitch` tell that the server
    /// turned that angle by an amount instead of setting it: an ender pearl or a refused move keeps
    /// the look this way, with an amount of 0. So a camera of the mod's own follows a `/tp` that turns
    /// the player and stays where it looks after a pearl. Not told while riding, when the packet moves
    /// nothing. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla ClientPacketListener.handleMovePlayer)"
    )]
    fn client_player_position(
        position: [f64; 3],
        yaw: f32,
        pitch: f32,
        relative_yaw: bool,
        relative_pitch: bool,
    );
}
