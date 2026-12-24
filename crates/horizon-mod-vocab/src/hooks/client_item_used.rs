//! The `client_item_used` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// A use click of this client's player acted: the entity or block aimed at, or the item in
    /// `hand`, answered `Minecraft.startUseItem` with a result that consumes the action
    /// (`InteractionResult.consumesAction`). `result` is `Success` when the client swung the hand
    /// for it and `Consume` when it did not (a bow drawn, food started, a use whose swing the
    /// server makes). Fires once per click, after the client's own prediction (a placed block is
    /// already off the stack) and before the server hears of the tick; a refused use
    /// (`InteractionResult.Fail`), a passing one and a click a mod cancelled fire nothing.
    /// Client-side only.
    #[hook(side = "client", contract = "listen", cancellable = false)]
    fn client_item_used(hand: Hand, result: InteractionResult);
}
