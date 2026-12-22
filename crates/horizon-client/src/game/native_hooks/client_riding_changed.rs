use super::*;

impl Game<'_> {
    /// `rider` rides `vehicle` now, or nothing; it rode `was` and stood at `position`.
    pub(in crate::game) fn native_client_riding_changed(
        &mut self,
        rider: u32,
        vehicle: Option<u32>,
        was: Option<u32>,
        position: [f64; 3],
    ) {
        self.fire_client_riding_changed(rider, vehicle, was, position);
    }
}
