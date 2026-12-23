//! The `hanging_place` hook: declarations the mod API generator reads (see `hooks/mod.rs`).
// catalog-order: 0245

pub trait Hooks {
    /// A server player places a hanging entity: an item frame
    /// (`minecraft:item_frame`, `minecraft:glow_item_frame`), a painting
    /// (`minecraft:painting`) or a leash knot (`minecraft:leash_knot`, when a
    /// lead is tied to a fence that has none yet), `kind` its entity type and
    /// `pos` the block it takes (the fence's for a knot). Where
    /// `HangingEntityItem.useOn` and `LeadItem.useOn` create it, once it is
    /// known to fit and before anything is placed or used up. Set `cancel`
    /// and nothing is placed: the item stays in the player's hand. The
    /// player's state is swapped in, so `PlayerRef::tell` answers them. Every
    /// player of a server is heard, a single player too (their world runs on a
    /// server thread they join); `/summon` and a dispenser are not, nor is a
    /// lead tied to a mob or a boat. `dimension` is its level's id,
    /// `stack` the item it is placed with and `entity` the network id a frame or a painting has
    /// once it hangs (none for a knot), so what the stack carries can be kept for it; no such
    /// entity exists yet here.
    #[hook(
        side = "server",
        contract = "cancel",
        out = "cancel",
        cancellable = true,
        version = 2,
        neoforge = "none (vanilla HangingEntityItem.useOn; NeoForge adds no event or extension for it); PlayerInteractEvent.RightClickBlock fires before it"
    )]
    fn hanging_place(
        player: u128,
        name: &str,
        kind: &str,
        pos: [i32; 3],
        cancel: &mut bool,
        dimension: &str,
        entity: Option<u32>,
        stack: Option<&ItemStack>,
    );
}
