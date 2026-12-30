use super::*;

impl Game<'_> {
    /// A click took the result of a station whose input slots held `inputs`.
    pub(in crate::game) fn native_station_result_take(
        &mut self,
        call: mod_api::__private::StationResultTakeCall<'_>,
    ) {
        self.fire_station_result_take(call);
    }
}
