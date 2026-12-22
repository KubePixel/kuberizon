use super::*;

impl Game<'_> {
    /// How far down a mod draws the chat screen's input box and the band behind it.
    pub(in crate::game) fn native_chat_input_offset(&mut self, y_offset: &mut f32) {
        self.fire_chat_input_offset(y_offset);
    }
}
