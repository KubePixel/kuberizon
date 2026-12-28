use super::*;
use horizon_client::hud::Rect;

impl Game<'_> {
    /// A column of rain or snow is about to be drawn; a mod may colour it or change its texture.
    pub(in crate::game) fn native_weather_column(
        &self,
        call: mod_api::__private::WeatherColumnCall<'_>,
    ) {
        self.fire_weather_column(call);
    }
    /// [`Self::native_weather_column`] for a column drawn with `sprite`: the colour its vertices
    /// are multiplied by, and its sprite.
    pub(in crate::game) fn weather_column_look(
        &self,
        pos: [i32; 3],
        snow: bool,
        sprite: Rect,
    ) -> ([f32; 3], Rect) {
        let (mut color, mut texture) = ([1.0; 3], None);
        self.native_weather_column(mod_api::__private::WeatherColumnCall {
            pos,
            snow,
            color: &mut color,
            texture: &mut texture,
        });
        let color = color.map(|v| if v.is_nan() { 1.0 } else { v.clamp(0.0, 1.0) });
        let own = texture.and_then(|name| self.gui.atlas.sprites.get(&name).copied());
        (color, own.unwrap_or(sprite))
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;

    struct Blue;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Blue {
        fn weather_column(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::WeatherColumnEvent<'_>,
        ) {
            if !event.snow {
                *event.color = [0.25, f32::NAN, 2.0];
                *event.texture = Some(match event.pos {
                    [1, 64, 2] => "environment/snow".to_owned(),
                    _ => "nobody:environment/rain".to_owned(),
                });
            }
        }
    }

    /// Rain takes a mod's colour and texture, snow it left alone does not, and a texture that is
    /// not there keeps the pack's.
    #[test]
    #[ignore = "daily"]
    fn a_mod_colours_the_rain() {
        with_client_game(|game| {
            let sprite = |name: &str| game.gui.atlas.sprites.get(name).copied().unwrap();
            let (rain, snow) = (sprite("environment/rain"), sprite("environment/snow"));
            assert_ne!((rain.u0, rain.v0), (snow.u0, snow.v0));
            let mods = vec![mod_api::ModEntry::new("blue", Box::new(Blue))];
            mod_platform::testing::with_mods(mods.into(), || {
                let look = |pos, falls, sprite| {
                    let (color, rect) = game.weather_column_look(pos, falls, sprite);
                    (color, [rect.u0, rect.v0])
                };
                let blue = [0.25, 1.0, 1.0];
                assert_eq!(
                    look([1, 64, 2], false, rain),
                    (blue, [snow.u0, snow.v0]),
                    "the mod's texture"
                );
                assert_eq!(look([0; 3], false, rain), (blue, [rain.u0, rain.v0]));
                assert_eq!(look([1, 64, 2], true, snow), ([1.0; 3], [snow.u0, snow.v0]));
            });
        });
    }
}
