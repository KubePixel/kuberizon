use super::*;

impl Game<'_> {
    pub(in crate::game) fn native_night_vision_scale(
        &self,
        call: mod_api::__private::NightVisionScaleCall<'_>,
    ) {
        self.fire_night_vision_scale(call);
    }

    /// `GameRenderer.nightVisionScale` for an effect with `duration` ticks left, as mods change it.
    pub(in crate::game) fn night_vision_scale(&self, duration: i32, partial_tick: f32) -> f32 {
        // MobEffectInstance.endsWithin(200); -1 is infinite.
        let vanilla = if !(0..=200).contains(&duration) {
            1.0
        } else {
            0.7 + ((duration as f32 - partial_tick) * std::f32::consts::PI * 0.2).sin() * 0.3
        };
        let mut scale = vanilla;
        self.native_night_vision_scale(mod_api::__private::NightVisionScaleCall {
            duration,
            partial_tick,
            scale: &mut scale,
        });
        if scale.is_nan() {
            vanilla
        } else {
            scale.clamp(0.0, 1.0)
        }
    }
}
