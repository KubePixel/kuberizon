use super::*;

impl Game<'_> {
    pub(in crate::game) fn native_leave_bed_button(
        &self,
        call: mod_api::__private::LeaveBedButtonCall<'_>,
    ) {
        self.fire_leave_bed_button(call);
    }

    /// Whether a sleeper's chat shows its Leave Bed button.
    pub(in crate::game) fn leave_bed_shown(&self) -> bool {
        let mut visible = true;
        self.native_leave_bed_button(mod_api::__private::LeaveBedButtonCall {
            visible: &mut visible,
        });
        visible
    }
}
