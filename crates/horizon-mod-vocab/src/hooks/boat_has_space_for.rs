//! The `boat_has_space_for` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether `entity`, which `boat` just touched, fits in it (`AbstractBoat.hasEnoughSpaceFor`):
    /// `fits` arrives as vanilla's answer, true for one narrower than the boat (1.375 blocks). Set it to
    /// true and a wide mob boards by walking in, if the boat has a seat and nothing else keeps it out
    /// (`#cannot_be_pushed_onto_boats`, the boarding cooldown); to false and it is pushed away. Server.
    #[hook(
        side = "server",
        contract = "listen",
        host = "read",
        neoforge = "none (vanilla AbstractBoat.hasEnoughSpaceFor)"
    )]
    fn boat_has_space_for();
}
