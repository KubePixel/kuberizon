use super::*;
use horizon_client::environment::Sky;

impl Game<'_> {
    /// What the frame's sky, fog and clouds are drawn with; a mod may change it.
    pub(in crate::game) fn native_sky_attributes(
        &self,
        call: mod_api::__private::SkyAttributesCall<'_>,
    ) {
        self.fire_sky_attributes(call);
    }
    /// Asks the mods for their changes to `sky` ([`Self::native_sky_attributes`]).
    pub(in crate::game) fn ask_sky_attributes(
        &self,
        sky: &mut Sky,
        partial: f32,
        camera: [f64; 3],
    ) {
        if self.title.is_some() || !mod_api::__private::listened(mod_api::HookId::SkyAttributes) {
            return;
        }
        let was = *sky;
        self.native_sky_attributes(mod_api::__private::SkyAttributesCall {
            partial,
            camera,
            sky_color: &mut sky.sky_color,
            fog_color: &mut sky.fog_color,
            fog_start: &mut sky.fog_start,
            fog_end: &mut sky.fog_end,
            sunrise_color: &mut sky.sunrise_color,
            cloud_color: &mut sky.cloud_color,
            cloud_height: &mut sky.cloud_height,
            star_brightness: &mut sky.star_brightness,
        });
        sky.sky_color = colour(sky.sky_color, was.sky_color);
        sky.fog_color = colour(sky.fog_color, was.fog_color);
        sky.sunrise_color = colour(sky.sunrise_color, was.sunrise_color);
        sky.cloud_color = colour(sky.cloud_color, was.cloud_color);
        [sky.star_brightness] = colour([sky.star_brightness], [was.star_brightness]);
        for (now, was) in [
            (&mut sky.fog_start, was.fog_start),
            (&mut sky.fog_end, was.fog_end),
            (&mut sky.cloud_height, was.cloud_height),
        ] {
            if !now.is_finite() {
                *now = was;
            }
        }
    }
}

/// `asked` within 0..=1, or `was` when a part of it isn't finite.
fn colour<const N: usize>(asked: [f32; N], was: [f32; N]) -> [f32; N] {
    if asked == was || !asked.iter().all(|v| v.is_finite()) {
        return was;
    }
    asked.map(|v| v.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::Sky;
    use crate::game::native_entity_refs::tests::with_client_game;

    struct Dusk;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Dusk {
        fn sky_attributes(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::SkyAttributesEvent<'_>,
        ) {
            assert_eq!((event.partial, event.camera), (0.5, [1.0, 70.0, -3.0]));
            assert_eq!(*event.sky_color, [0.25; 3]);
            *event.sky_color = [0.5, 2.0, -1.0];
            *event.fog_color = [f32::NAN, 0.0, 0.0];
            event.sunrise_color[3] = 0.0;
            event.cloud_color[0] = 0.5;
            *event.fog_start = -8.0;
            *event.fog_end = f32::INFINITY;
            *event.cloud_height += 128.0;
            *event.star_brightness = 1.5;
        }
    }

    /// The frame's sky takes a mod's colours and distances; one that is no number is undone alone.
    #[test]
    #[ignore = "daily"]
    fn a_mod_changes_the_frames_sky() {
        let plain = Sky {
            sky_color: [0.25; 3],
            fog_color: [0.75; 3],
            sunrise_color: [1.0; 4],
            cloud_color: [1.0; 4],
            fog_end: 1024.0,
            cloud_height: 192.33,
            ..Sky::default()
        };
        with_client_game(|game| {
            let ask = |sky: &mut Sky| game.ask_sky_attributes(sky, 0.5, [1.0, 70.0, -3.0]);
            let mut sky = plain;
            ask(&mut sky);
            assert_eq!(sky.sky_color, plain.sky_color, "nobody listens");
            let mods = vec![mod_api::ModEntry::new("dusk", Box::new(Dusk))];
            mod_platform::testing::with_mods(mods.into(), || ask(&mut sky));
            assert_eq!(sky.sky_color, [0.5, 1.0, 0.0]);
            assert_eq!(sky.fog_color, plain.fog_color);
            assert_eq!(sky.sunrise_color, [1.0, 1.0, 1.0, 0.0]);
            assert_eq!(sky.cloud_color, [0.5, 1.0, 1.0, 1.0]);
            assert_eq!((sky.fog_start, sky.fog_end), (-8.0, 1024.0));
            assert_eq!(sky.cloud_height, 192.33 + 128.0);
            assert_eq!(sky.star_brightness, 1.0);
        });
    }
}
