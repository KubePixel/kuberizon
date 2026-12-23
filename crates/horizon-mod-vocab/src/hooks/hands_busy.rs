//! The `hands_busy` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether this window's player has busy hands (`LocalPlayer.isHandsBusy`): `busy` arrives true
    /// while they row a boat they steer, or while their vehicle keeps its rider from interacting
    /// (`rider_can_interact`). Set it to false and the held items stay in view, and use, attack and
    /// pick work while rowing; set it to true and the hands go down and do nothing. The last
    /// listener's answer counts. Asked a few times each tick and each frame. Client-side.
    #[hook(side = "client", contract = "listen", neoforge = "none")]
    fn hands_busy();
}
