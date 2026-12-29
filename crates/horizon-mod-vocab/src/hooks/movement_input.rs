//! The `movement_input` hooks and helpers: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Local player movement input, after reading it and before applying it.
    /// All seven keys are independent; opposing direction keys cancel. If any
    /// direction key changes, its keyboard direction replaces axis edits and
    /// controller input. Otherwise axis edits stand and update packet flags.
    /// `sprint` is the sprint key: setting a pressed one false holds sprint off this
    /// tick, true requests vanilla eligibility, and left as it is the vanilla latch and
    /// double tap go on.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "MovementInputUpdateEvent",
        version = 2,
        cancellable = false
    )]
    fn movement_input(
        forward: &mut f32,
        strafe: &mut f32,
        jump: &mut bool,
        sneak: &mut bool,
        forward_key: &mut bool,
        backward_key: &mut bool,
        left_key: &mut bool,
        right_key: &mut bool,
        sprint: &mut bool,
    );
}
