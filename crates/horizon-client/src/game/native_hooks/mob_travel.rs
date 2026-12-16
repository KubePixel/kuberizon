use super::*;

impl NativeHookHost<'_> {
    /// `mob` is about to travel (`LivingEntity.travel`, HEAD) with `input` and its `velocity`,
    /// which a mod may rewrite; `cancel` skips the travel. Fired inside the mob's tick.
    /// Server-side.
    pub(in crate::game) fn native_mob_travel(
        &self,
        mob: MobRef,
        input: &mut [f64; 3],
        velocity: &mut [f64; 3],
        cancel: &mut bool,
    ) {
        self.fire_mob_travel(mob, input, velocity, cancel);
    }
}
