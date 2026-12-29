//! The `player_look_turn` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The local player's view is about to turn by a look (`Entity.turn` of the `LocalPlayer`),
    /// from the mouse or a controller: `x` and `y` are its arguments, a view turning 0.15 degrees
    /// for each (`x` to the right, `y` down), after sensitivity, inversion and the cinematic
    /// camera's smoothing (`mouse_look_delta` comes before them). Set `cancel` for a mod that
    /// turns something else by it, a camera of its own: the view stays, and the movement is
    /// spent. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla Entity.turn)"
    )]
    fn player_look_turn(x: f64, y: f64, cancel: &mut bool);
}
