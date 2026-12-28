//! The `render_lightning_bolt` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The lightning bolt of entity `id` at `pos` is about to be drawn
    /// (`LightningBoltRenderer.submit`). `seed` shapes it and changes each time it flashes again;
    /// `age` is its ticks alive, the frame's partial tick included. Cancel to leave it out,
    /// for a mod that draws its own from the same values or hides the bolt of a dry storm; its
    /// flash, thunder and strike stay. Asked each frame for each bolt near enough to be drawn.
    /// Client-side.
    #[hook(
        side = "client",
        contract = "cancel",
        out = "cancel",
        neoforge = "none (vanilla LightningBoltRenderer.submit)"
    )]
    fn render_lightning_bolt(id: i32, pos: [f64; 3], seed: i64, age: f32, cancel: &mut bool);
}
