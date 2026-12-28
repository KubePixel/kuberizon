use super::*;

impl Game<'_> {
    /// A lightning bolt is about to be drawn; a mod may draw its own instead.
    pub(in crate::game) fn native_render_lightning_bolt(
        &self,
        call: mod_api::__private::RenderLightningBoltCall<'_>,
    ) {
        self.fire_render_lightning_bolt(call);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;

    struct Dry(std::sync::Mutex<Vec<(i32, [f64; 3], f32)>>);
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for &'static Dry {
        fn render_lightning_bolt(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::RenderLightningBoltEvent,
        ) -> mod_api::Flow {
            let seen = (event.id, event.pos, event.age);
            self.0.lock().unwrap().push(seen);
            if event.id == 7 {
                mod_api::Flow::Cancel
            } else {
                mod_api::Flow::Continue
            }
        }
    }

    /// A mod is told of each bolt near the camera and leaves one of them out.
    #[test]
    #[ignore = "daily"]
    fn a_mod_leaves_out_a_bolt() {
        static DRY: Dry = Dry(std::sync::Mutex::new(Vec::new()));
        with_client_game(|game| {
            game.spawn_remote_bolt(7, [1.0, 64.0, 2.0]);
            game.spawn_remote_bolt(8, [3.0, 64.0, 2.0]);
            game.spawn_remote_bolt(9, [9000.0, 64.0, 2.0]);
            let drawn = |game: &crate::game::Game<'_>| -> Vec<_> {
                let camera = glam::DVec3::new(0.0, 64.0, 0.0);
                game.bolt_instances(camera, 0.5)
                    .iter()
                    .map(|b| b.at[0])
                    .collect()
            };
            assert_eq!(drawn(game), [1.0, 3.0]);
            let mods = vec![mod_api::ModEntry::new("dry", Box::new(&DRY))];
            mod_platform::testing::with_mods(mods.into(), || {
                assert_eq!(drawn(game), [3.0]);
            });
            assert_eq!(
                *DRY.0.lock().unwrap(),
                [(7, [1.0, 64.0, 2.0], 0.5), (8, [3.0, 64.0, 2.0], 0.5)]
            );
        });
    }
}
