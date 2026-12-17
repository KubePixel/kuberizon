//! The `cem_animation_start` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Before a resource pack's custom entity model animates (OptiFine CEM / Entity Model
    /// Features `.jem` animations; EMF's `EMFAnimationHook.onAnimationStart`, its vanilla-model
    /// and pause conditions and its singleton animation variables). Asked once a frame for each
    /// mob or player the world draws whose body has a custom model with animations, after its
    /// `render_living_pre` (and `player_model_pose`) were not canceled. Client-side.
    /// `entity` is its render state (`host.entity(entity.id)` gives its UUID and the rest, as
    /// EMF's `getCurrentEntity` does) and `model` the model's name (`zombie`, `player`).
    /// `parts` holds the model's named parts as vanilla's animation posed them, before the pack's
    /// expressions read them: write a part's `pose` or `visible` through `parts.get_mut(name)`
    /// and the pack's animation starts from that (EMF's crouch repair). `variables` arrives
    /// empty: push `(name, value)` for the variables a mod registered with
    /// `register_cem_variable` to answer them for this entity this frame (unanswered ones read
    /// 0). Set `use_vanilla` to draw the vanilla model, armour and layers instead of the pack's
    /// this frame (EMF's `registerVanillaModelCondition`); `cem_animation_end` is then not
    /// asked. Set `canceled` to leave the pack's expressions out this frame (EMF's pause
    /// condition, or a start hook returning true): the parts keep vanilla's pose and what the
    /// listeners wrote, and the model's `var.*` keep their values. Every listener sees what the
    /// ones before it wrote. Armour and held items follow the body's posed parts (there is no
    /// separate copy to the armour model, EMF's `onBipedPoseCopyEnd`).
    #[hook(
        side = "client",
        contract = "cancel",
        out = "canceled",
        neoforge = "none (Entity Model Features EMFAnimationApi)"
    )]
    fn cem_animation_start(
        entity: &MobRender<'_>,
        model: &str,
        parts: &mut CemParts,
        variables: &mut Vec<(String, f32)>,
        use_vanilla: &mut bool,
        canceled: &mut bool,
    );
}
