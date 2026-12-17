//! The `cem_animation_end` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// After a resource pack's custom entity model animated (EMF's
    /// `EMFAnimationHook.onAnimationEnd`): asked right after `cem_animation_start` for the same
    /// entity, unless a listener there set `use_vanilla`. Client-side. `entity` and `model` are
    /// as there; `canceled` says whether the pack's expressions were left out this frame.
    /// `parts` holds the model's named parts as the pack's animation left them: write a part's
    /// `pose` or `visible` through `parts.get_mut(name)` (EMF's pose restore) and the body, its
    /// armour and the items it holds are drawn that way. Every listener sees what the ones
    /// before it wrote.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (Entity Model Features EMFAnimationApi)"
    )]
    fn cem_animation_end(entity: &MobRender<'_>, model: &str, parts: &mut CemParts, canceled: bool);
}
