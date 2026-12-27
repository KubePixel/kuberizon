use super::*;

impl Game<'_> {
    /// A waypoint is about to be shown to a player or to move on their bar.
    pub(in crate::game) fn native_waypoint_tracked(
        &mut self,
        call: mod_api::__private::WaypointTrackedCall<'_>,
    ) {
        self.fire_waypoint_tracked(call);
    }
}
