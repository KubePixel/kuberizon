use super::*;

impl Game<'_> {
    /// Where the mods put a HUD layer, from its own place, in GUI pixels.
    pub(in crate::game) fn native_gui_layer_offset(
        &self,
        call: mod_api::__private::GuiLayerOffsetCall<'_>,
    ) {
        self.fire_gui_layer_offset(call);
    }
    /// Moves what HUD layer `layer` drew since `start` to where the mods put it.
    pub(super) fn offset_gui_layer(&self, layer: &str, batch: &mut HudBatch, start: usize) {
        if batch.vertices.len() <= start
            || !mod_api::__private::listened(mod_api::HookId::GuiLayerOffset)
        {
            return;
        }
        let mut offset = [0.0; 2];
        self.native_gui_layer_offset(mod_api::__private::GuiLayerOffsetCall {
            layer,
            offset: &mut offset,
        });
        let [x, y] = offset;
        if offset != [0.0; 2] && x.is_finite() && y.is_finite() {
            batch.pose_since(start, [0.0; 2], [1.0, 0.0, x, 0.0, 1.0, y]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{ClientHost, GuiLayerOffsetEvent, GuiLayerPostEvent, Hooks, ModEntry};

    /// Lifts the health rows, gives the chat a broken place, and draws after each layer.
    struct Lift;
    #[mod_api::__subscriptions]
    impl Hooks for Lift {
        fn gui_layer_offset(&self, _: &dyn ClientHost, event: &mut GuiLayerOffsetEvent<'_>) {
            match event.layer {
                "minecraft:player_health" => *event.offset = [3.0, -16.0],
                "minecraft:chat" => *event.offset = [f32::NAN, 5.0],
                _ => {}
            }
        }
        fn gui_layer_post(&self, _: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
            event.draw.fill([0.0, 0.0, 4.0, 4.0], 0xFF00_FF00);
        }
    }

    /// A layer moves with its scissor; the others, and what a mod draws around it, stay.
    #[test]
    #[ignore = "daily"]
    fn a_mod_moves_one_layer_of_the_hud() {
        let mods: mod_api::Mods = vec![ModEntry::new("lift", Box::new(Lift))].into();
        mod_platform::testing::with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                let mut batch = HudBatch::new([854, 480], game.settings.gui_scale_inputs());
                let place = [122.0, 180.0, 80.0, 9.0];
                let bounds = |game: &mut Game<'_>, batch: &mut HudBatch, layer: &str| {
                    let start = batch.vertices.len();
                    game.gui_layer(layer, batch, |g, batch| {
                        let [x, y, w, h] = place;
                        batch.fill(&g.gui.atlas, x, y, w, h, u32::MAX);
                    });
                    let posts = &batch.vertices[start + 6..];
                    assert!(posts.iter().all(|v| v.pos[0] <= 4.0 && v.pos[1] <= 4.0));
                    batch.vertices[start].pos
                };
                let health = bounds(game, &mut batch, "minecraft:player_health");
                let hotbar = bounds(game, &mut batch, "minecraft:hotbar");
                let chat = bounds(game, &mut batch, "minecraft:chat");
                assert_eq!([health[0] - hotbar[0], health[1] - hotbar[1]], [3.0, -16.0]);
                assert_eq!(chat, hotbar, "an offset that is not finite moves nothing");
                game.hud_layers_drawn.next_frame();
                assert_eq!(
                    game.hud_layer_bounds("minecraft:player_health"),
                    Some([125.0, 164.0, 80.0, 9.0])
                );
                assert_eq!(game.hud_layer_bounds("minecraft:hotbar"), Some(place));
            });
        });
    }
}
