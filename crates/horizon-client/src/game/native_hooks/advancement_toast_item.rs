use super::*;

impl Game<'_> {
    /// How the item of `advancement`'s toast is moved and turned this frame.
    pub(in crate::game) fn native_advancement_toast_item(
        &self,
        call: mod_api::__private::AdvancementToastItemCall<'_>,
    ) {
        self.fire_advancement_toast_item(call);
    }
}
