use super::*;
use crate::game::{api_values::TryIntoEngine, host::draw::GameDrawContext};
use horizon_client::title::WorldRow;

impl Game<'_> {
    pub(in crate::game) fn native_world_list_row_decorations(
        &self,
        call: mod_api::__private::WorldListRowDecorationsCall<'_>,
    ) {
        self.fire_world_list_row_decorations(call);
    }

    pub(in crate::game) fn decorate_world_row(
        &self,
        row: WorldRow<'_>,
        batch: &mut HudBatch,
    ) -> Vec<horizon_client::text::Text> {
        let first = batch.vertices.len();
        let mut tooltip = Vec::new();
        {
            let mut draw = GameDrawContext::new(self, batch);
            self.native_world_list_row_decorations(
                mod_api::__private::WorldListRowDecorationsCall {
                    level_id: &row.world.folder,
                    name: &row.world.name,
                    rect: row.rect,
                    visible_rect: row.visible_rect,
                    mouse: row.mouse,
                    draw: &mut draw,
                    tooltip: &mut tooltip,
                },
            );
        }
        if batch.vertices.len() > first {
            let [x, y, w, h] = row.visible_rect;
            batch.clip_since(first, x, y, x + w, y + h);
        }
        if row.mouse.is_some() {
            tooltip.try_into_engine(&()).unwrap_or_default()
        } else {
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use horizon_client::hud::rgba;
    use horizon_core::nbt::Tag;
    use mod_api::{ClientHost, Hooks, ModEntry, Text, WorldListRowDecorationsEvent};
    use std::sync::{Arc, Mutex};

    type Seen = (String, String, [f32; 4], [f32; 4], Option<[f32; 2]>);
    #[derive(Default)]
    struct Stars {
        seen: Mutex<Vec<Seen>>,
        tooltip: Mutex<bool>,
    }
    struct Star(Arc<Stars>);
    #[mod_api::__subscriptions]
    impl Hooks for Star {
        fn world_list_row_decorations(
            &self,
            _: &dyn ClientHost,
            event: &mut WorldListRowDecorationsEvent<'_>,
        ) {
            self.0.seen.lock().unwrap().push((
                event.level_id.to_owned(),
                event.name.to_owned(),
                event.rect,
                event.visible_rect,
                event.mouse,
            ));
            event.draw.fill(event.rect, 0xFF1379D3);
            if *self.0.tooltip.lock().unwrap() {
                event.tooltip.push(Text::literal("Starred"));
            }
        }
    }

    /// At 320 by 240 the list spans y 49 to 180 and its rows, 270 by 36, start at x 25, y 51.
    #[test]
    #[ignore = "daily"]
    fn a_mod_draws_on_each_visible_world_row() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..5_i64 {
            horizon_client::save::write_dat(
                &dir.path().join(format!("w{i}")).join("level.dat"),
                Tag::compound([(
                    "Data",
                    Tag::compound([
                        (
                            "LevelName",
                            Tag::String(format!("World {i}").as_str().into()),
                        ),
                        ("LastPlayed", Tag::Long(5000 - i)),
                    ]),
                )]),
            )
            .unwrap();
        }
        let stars = Arc::new(Stars::default());
        let mods = vec![ModEntry::new("star", Box::new(Star(stars.clone())))].into();
        mod_platform::testing::with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                let mut title = game.new_title(dir.path().to_owned());
                title.enter_singleplayer();
                game.title = Some(title);
                game.screen = crate::game::Screen::Playing;
                game.cursor = (100.0, 90.0);
                let batch = game.hud_layers([320, 240]);
                let row = |i: usize, height: f32, mouse| {
                    let y = 51.0 + i as f32 * 36.0;
                    let rect = [25.0, y, 270.0, 36.0];
                    let visible = [25.0, y, 270.0, height];
                    (format!("w{i}"), format!("World {i}"), rect, visible, mouse)
                };
                assert_eq!(
                    *stars.seen.lock().unwrap(),
                    [
                        row(0, 36.0, None),
                        row(1, 36.0, Some([100.0, 90.0])),
                        row(2, 36.0, None),
                        row(3, 21.0, None),
                    ]
                );
                let blue = batch
                    .vertices
                    .iter()
                    .filter(|v| v.color == rgba(19, 121, 211, 255));
                let bottom = blue.clone().map(|v| v.pos[1]).fold(0.0, f32::max);
                assert_eq!(
                    (blue.count(), bottom),
                    (4 * 6, 180.0),
                    "clipped to the list"
                );
                *stars.tooltip.lock().unwrap() = true;
                let more = game.hud_layers([320, 240]);
                assert!(
                    more.vertices.len() > batch.vertices.len(),
                    "the tooltip draws"
                );
            });
        });
    }
}
