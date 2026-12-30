//! A server player's item use that acted (see `hooks/mod.rs`).
pub trait Hooks {
    /// `ServerPlayerGameMode.useItem` answered a result that consumes the action
    /// (`InteractionResult.consumesAction`): `player` used the item in `hand` at the air, or after
    /// the block or entity aimed at passed. `stack` is the stack as it was before the use. A use
    /// that passes or fails fires nothing, nor does one on a block (`ItemStack.useOn`). Food, a
    /// bow or a shield fire as they are raised. Server-side.
    #[hook(
        side = "server",
        contract = "listen",
        neoforge = "none (vanilla ServerPlayerGameMode.useItem)"
    )]
    fn player_item_used(player: u128, hand: Hand, stack: &ItemStack);
}
