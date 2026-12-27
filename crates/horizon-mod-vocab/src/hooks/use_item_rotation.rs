//! The `use_item_rotation` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The look the server uses an item with (`ServerboundUseItemPacket`'s rotation), asked each
    /// time this window's player uses the item of `hand` on no block or entity: `yaw` and `pitch`
    /// arrive as the player's own, in degrees. Change them and a pearl, a bow or a bucket goes where
    /// they point, for example to the crosshair of a camera beside the player, while the body keeps
    /// its look on this screen. The server turns the player to them, until the next move packet
    /// that carries a look. What this client foretells of the use (a bucket's block) still follows
    /// the body. A value that is not finite leaves the player's own look. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla MultiPlayerGameMode.useItem)"
    )]
    fn use_item_rotation(hand: Hand, yaw: &mut f32, pitch: &mut f32);
}
