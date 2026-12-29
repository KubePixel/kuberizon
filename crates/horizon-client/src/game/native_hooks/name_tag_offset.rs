use super::*;

impl Game<'_> {
    pub(in crate::game) fn native_name_tag_offset(
        &self,
        call: mod_api::__private::NameTagOffsetCall<'_>,
    ) {
        self.fire_name_tag_offset(call);
    }

    /// `at`, the place of `entity`'s name tag, as the mods move it.
    pub(in crate::game) fn moved_name_tag(
        &self,
        entity: u32,
        kind: &str,
        at: glam::DVec3,
    ) -> glam::DVec3 {
        let mut offset = [0.0; 3];
        self.native_name_tag_offset(mod_api::__private::NameTagOffsetCall {
            entity,
            kind,
            offset: &mut offset,
        });
        let moved = at + glam::DVec3::from_array(offset);
        if moved.is_finite() { moved } else { at }
    }
}
