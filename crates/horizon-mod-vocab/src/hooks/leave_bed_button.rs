//! The `leave_bed_button` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Whether the chat screen of a sleeper has its Leave Bed button
    /// (`InBedChatScreen.leaveBedButton.visible`), asked each frame and at each click: false
    /// neither draws it nor lets a click press it. Escape still leaves the bed. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla InBedChatScreen.leaveBedButton)"
    )]
    fn leave_bed_button(visible: &mut bool);
}
