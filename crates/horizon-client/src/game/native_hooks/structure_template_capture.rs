use super::*;

impl Game<'_> {
    /// A template is filled from the box at `origin` of `size` in `level`; mods add `data` to
    /// its NBT root. Server-side, read-only host.
    pub(in crate::game) fn native_structure_template_capture(
        &self,
        level: LevelRef,
        origin: [i32; 3],
        size: [i32; 3],
        data: &mut Compound,
    ) {
        self.fire_structure_template_capture(level, origin, size, data);
    }
}
