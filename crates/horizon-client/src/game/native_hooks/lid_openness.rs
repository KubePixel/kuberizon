use super::*;

impl Game<'_> {
    /// How far open a chest's or shulker box's lid is drawn, before its model is posed.
    pub(in crate::game) fn native_lid_openness(
        &self,
        call: mod_api::__private::LidOpennessCall<'_>,
    ) {
        self.fire_lid_openness(call);
    }
}

impl Game<'_> {
    /// The openness and turn of the lid at `pos`, vanilla's `open` unless a mod changes them.
    pub(in crate::game) fn drawn_lid(&self, pos: [i32; 3], open: f32) -> [f32; 2] {
        if !mod_api::__private::listened(mod_api::HookId::LidOpenness) {
            return [open; 2];
        }
        let (mut openness, mut turn) = (open, open);
        self.native_lid_openness(mod_api::__private::LidOpennessCall {
            pos,
            openness: &mut openness,
            turn: &mut turn,
        });
        [openness, turn].map(|v| if v.is_finite() { v } else { open })
    }
}
