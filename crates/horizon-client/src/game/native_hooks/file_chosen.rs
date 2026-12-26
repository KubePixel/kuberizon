use super::*;

impl Game<'_> {
    /// The player is done with the file dialog of `mod_id`.
    pub(in crate::game) fn native_file_chosen(
        &mut self,
        mod_id: &str,
        request: u32,
        name: Option<&str>,
        data: Option<&[u8]>,
        failed: bool,
    ) {
        self.fire_file_chosen(mod_id, request, name, data, failed);
    }
}
