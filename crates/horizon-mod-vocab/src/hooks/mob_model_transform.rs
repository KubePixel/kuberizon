//! The `mob_model_transform` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Moves a mob's whole model and every layer drawn on it (saddle, armour, wool, held items)
    /// this frame, as a mod moves the pose stack where `LivingEntityRenderer.submit` calls
    /// `scale`. Asked once a frame for each mob drawn that is no player, after its
    /// `render_living_pre` was not canceled and before its `cem_animation_start`; players have
    /// `player_model_pose`. Client-side. `mob` is its render state. `transform` is a row-major
    /// 3x4 matrix, the identity on entry, in blocks in the model's space there: origin at the
    /// feet, turned with the body, +x its left, +y down, -z ahead, before the mob's own scale.
    /// One with a non-finite value is ignored. Its shadow, name and rider stay where they are.
    /// Every listener sees what the ones before it wrote.
    #[hook(
        side = "client",
        contract = "listen",
        neoforge = "none (vanilla LivingEntityRenderer.scale)"
    )]
    fn mob_model_transform(mob: &MobRender<'_>, transform: &mut [f32; 12]);
}
