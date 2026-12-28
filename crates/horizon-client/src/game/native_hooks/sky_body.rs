use super::*;
use glam::Mat3;

impl Game<'_> {
    /// The sun, the moon or the sunrise is about to be placed; a mod may turn, resize or hide it.
    pub(in crate::game) fn native_sky_body(&self, call: mod_api::__private::SkyBodyCall<'_>) {
        self.fire_sky_body(call);
    }
    /// [`Self::native_sky_body`] for a body the game would draw with `turn` and half side `size`:
    /// what it is drawn with. A hidden body has no size: the renderer tells the sun from the moon
    /// by their quads' order, so both stay.
    pub(in crate::game) fn sky_body_pose(
        &self,
        body: mod_api::SkyBody,
        turn: Mat3,
        size: f32,
    ) -> (Mat3, f32) {
        let (mut turned, mut resized, mut shown) = (turn.to_cols_array_2d(), size, true);
        self.native_sky_body(mod_api::__private::SkyBodyCall {
            body,
            turn: &mut turned,
            size: &mut resized,
            shown: &mut shown,
        });
        let turned = Mat3::from_cols_array_2d(&turned);
        let size = if resized.is_finite() { resized } else { size };
        (
            if turned.is_finite() { turned } else { turn },
            if shown { size } else { 0.0 },
        )
    }
    /// Whether a mod leaves out the sunrise's fan.
    pub(in crate::game) fn hides_sunrise(&self) -> bool {
        self.sky_body_pose(mod_api::SkyBody::Sunrise, Mat3::IDENTITY, 1.0)
            .1
            == 0.0
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;

    struct Orbit;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Orbit {
        fn sky_body(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::SkyBodyEvent<'_>) {
            if event.body != mod_api::SkyBody::Sun {
                event.shown = false;
            } else {
                // Straight up, at half its size.
                *event.turn = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                event.size /= 2.0;
            }
        }
    }

    /// The sun stands where the mod turns it at the mod's size, and a hidden moon has no size.
    #[test]
    #[ignore = "daily"]
    fn a_mod_places_the_sun_and_hides_the_moon() {
        with_client_game(|game| {
            let sky = horizon_client::environment::Sky {
                sun_angle: 90.0,
                moon_angle: 270.0,
                ..Default::default()
            };
            let (own, _) = game.celestial_geometry(&sky, 0.0);
            assert_eq!(own.len(), 8);
            assert!(!game.hides_sunrise());
            let mods = vec![mod_api::ModEntry::new("orbit", Box::new(Orbit))];
            mod_platform::testing::with_mods(mods.into(), || {
                assert!(game.hides_sunrise());
                let (moved, _) = game.celestial_geometry(&sky, 0.0);
                let at: Vec<_> = moved.iter().map(|v| v.pos).collect();
                assert_eq!(
                    at[..4],
                    [
                        [-15.0, 100.0, -15.0],
                        [15.0, 100.0, -15.0],
                        [15.0, 100.0, 15.0],
                        [-15.0, 100.0, 15.0]
                    ]
                );
                assert_eq!(moved[0].uv, own[0].uv, "the same picture");
                assert!(at[4..].iter().all(|p| *p == at[4]), "nothing to draw");
            });
        });
    }
}
