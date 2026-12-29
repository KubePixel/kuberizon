use super::*;

impl Game<'_> {
    /// The terrain sections still coming in, for mods to change how.
    pub(in crate::game) fn native_terrain_sections(
        &self,
        call: mod_api::__private::TerrainSectionsCall<'_>,
    ) {
        self.fire_terrain_sections(call);
    }
}

impl Game<'_> {
    /// [`Self::native_terrain_sections`] for this frame, its answers handed to the renderer.
    pub(in crate::game) fn change_terrain_sections(&mut self, camera: [f64; 3]) {
        if !mod_api::__private::listened(mod_api::HookId::TerrainSections) {
            return;
        }
        let fade = self.settings.chunk_fade;
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        let mut sections = renderer.young_sections(fade);
        if !sections.is_empty() {
            self.native_terrain_sections(mod_api::__private::TerrainSectionsCall {
                camera,
                sections: &mut sections,
            });
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.set_section_looks(sections);
        }
    }
}
