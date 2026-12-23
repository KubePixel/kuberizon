use super::*;

impl Game<'_> {
    /// `LocalPlayer.isHandsBusy`, as the mods answer it.
    pub(in crate::game) fn native_hands_busy(&self, busy: &mut bool) {
        self.fire_hands_busy(busy);
    }
}
