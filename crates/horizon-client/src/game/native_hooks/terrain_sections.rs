use super::*;
use horizon_client::gfx::SectionLook;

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
        let young = renderer.young_sections(fade);
        if young.is_empty() {
            return;
        }
        let given: Vec<_> = young
            .iter()
            .map(|s| {
                mod_api::TerrainSection::new(s.origin, s.age, s.visibility, s.visibility >= 1.0)
            })
            .collect();
        let mut sections = given.clone();
        self.native_terrain_sections(mod_api::__private::TerrainSectionsCall {
            camera,
            sections: &mut sections,
        });
        let answers = young.iter().zip(&given).enumerate().map(|(i, (s, given))| {
            // A list cut short answers nothing for the sections it lost.
            let answer = sections.get(i).unwrap_or(given);
            (s.key, section_look(given, answer), answer.done)
        });
        if let Some(renderer) = &mut self.renderer {
            renderer.set_section_looks(answers);
        }
    }
}

/// What `answer` changes of `given`, as the renderer draws it; none when nothing.
fn section_look(
    given: &mod_api::TerrainSection,
    answer: &mod_api::TerrainSection,
) -> Option<SectionLook> {
    let finite = answer.visibility.is_finite() && answer.transform.iter().all(|v| v.is_finite());
    let same = answer.visibility == given.visibility
        && answer.mix == given.mix
        && answer.transform == given.transform;
    (finite && !same).then(|| SectionLook {
        visibility: (answer.visibility != given.visibility)
            .then(|| answer.visibility.clamp(0.0, 1.0)),
        mix: answer.mix,
        transform: answer.transform,
    })
}

#[cfg(test)]
mod tests {
    use super::section_look;
    use mod_api::TerrainSection;

    /// A section left alone keeps vanilla's fade-in; a change is drawn, held to 0 to 1, and a
    /// value that is no number changes nothing.
    #[test]
    fn an_answer_is_what_changed() {
        let given = TerrainSection::new([16, 64, -16], 0.375, 0.5, false);
        assert_eq!(section_look(&given, &given), None);
        let mut answer = given;
        answer.done = true;
        assert_eq!(section_look(&given, &answer), None);
        answer.transform[7] = -8.0;
        let look = section_look(&given, &answer).unwrap();
        assert_eq!((look.visibility, look.mix), (None, None));
        assert_eq!(look.transform[7], -8.0);
        answer.visibility = 1.5;
        assert_eq!(section_look(&given, &answer).unwrap().visibility, Some(1.0));
        answer.transform[0] = f32::NAN;
        assert_eq!(section_look(&given, &answer), None);
    }
}
