//! The `sky_flash` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Lightning lights the sky this frame (`ClientLevel.getSkyFlashTime` above 0): the sky turns paler and the
    /// level is lit as by day. Cancel to leave this frame as it was, for a mod whose dry storms do not flash;
    /// the bolt (`render_lightning_bolt`) and its thunder stay. Not asked when the player hides
    /// lightning flashes. Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla ClientLevel.getSkyFlashTime)"
    )]
    fn sky_flash(cancel: &mut bool);
}
