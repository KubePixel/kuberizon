use super::*;

impl Game<'_> {
    /// The `[yaw, pitch]` of a `ServerboundUseItemPacket` for `hand`.
    pub(in crate::game) fn use_item_look(&self, hand: mod_api::Hand) -> [f32; 2] {
        let own = [self.yaw, self.pitch];
        let [mut yaw, mut pitch] = own;
        self.native_use_item_rotation(mod_api::__private::UseItemRotationCall {
            hand,
            yaw: &mut yaw,
            pitch: &mut pitch,
        });
        if yaw.is_finite() && pitch.is_finite() {
            [yaw, pitch]
        } else {
            own
        }
    }

    /// The look an item is used with is about to be sent.
    pub(in crate::game) fn native_use_item_rotation(
        &self,
        call: mod_api::__private::UseItemRotationCall<'_>,
    ) {
        self.fire_use_item_rotation(call);
    }
}
