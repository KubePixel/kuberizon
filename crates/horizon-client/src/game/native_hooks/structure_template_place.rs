use super::*;

impl Game<'_> {
    /// A template whose NBT root is `template` was placed at `at` in `level` with `transform`.
    /// Server-side.
    pub(in crate::game) fn native_structure_template_place(
        &mut self,
        level: LevelRef,
        at: [i32; 3],
        template: &Compound,
        transform: mod_api::StructureTransform,
    ) {
        self.fire_structure_template_place(level, at, template, transform);
    }
}
