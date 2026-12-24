//! `screen_offset`: a mod moves the open screen, and the mouse goes along. `screen_texture`: a mod
//! gives a stock screen another texture.
use super::*;
use crate::game::native_entity_refs::tests::with_client_game;
use mod_api::{
    ClientHost, Hooks, ScreenOffsetEvent, ScreenRenderForegroundEvent, ScreenTextureEvent,
};
use std::sync::Mutex;

/// The offset it asks, and the screens and mouse it heard.
#[derive(Default)]
struct State {
    offset: [f32; 2],
    screens: Vec<String>,
    mouse: [f32; 2],
}

struct Slide(Arc<Mutex<State>>);

#[mod_api::__subscriptions]
impl Hooks for Slide {
    fn screen_offset(&self, _: &dyn ClientHost, event: &mut ScreenOffsetEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        state.screens.push(event.screen.to_owned());
        *event.offset = state.offset;
    }
    fn screen_render_foreground(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenRenderForegroundEvent<'_>,
    ) {
        self.0.lock().unwrap().mouse = event.screen.mouse;
        event.draw.fill([1.0, 2.0, 3.0, 4.0], 0xFF12_3456);
    }
}

const SIZE: [u32; 2] = [320, 240];

#[test]
#[ignore = "daily"]
fn a_mod_moves_the_open_screen_and_its_mouse() {
    let state: Arc<Mutex<State>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "slide",
        Box::new(Slide(state.clone())),
    )];
    mod_platform::testing::with_mods(mods.into(), || {
        with_client_game(|game| {
            game.title = None;
            game.ui.hide_gui = true;
            game.screen = Screen::Playing;
            game.hud_layers(SIZE);
            assert!(state.lock().unwrap().screens.is_empty(), "no screen");

            game.screen = Screen::Inventory;
            game.inventory[9] = Some(ItemStack::new("minecraft:stone", 5));
            game.carried = Some(ItemStack::new("minecraft:stick", 2));
            let batch = HudBatch::scratch(SIZE);
            let (ox, oy) = game.inventory_origin(&batch);
            let (sx, sy) = game.slot_position(9);
            let slot = (ox + sx + 8.0, oy + sy + 8.0);
            // What is drawn over the stone, and where the pointer is over the moved stone.
            game.move_cursor(slot);
            let still = game.hud_layers(SIZE);
            assert_eq!(state.lock().unwrap().mouse, [slot.0, slot.1]);

            let offset = [5.0, -24.0];
            state.lock().unwrap().offset = offset;
            game.move_cursor((slot.0 + offset[0], slot.1 + offset[1]));
            let moved = game.hud_layers(SIZE);
            assert_eq!(game.cursor, slot, "the pointer on the moved screen");
            assert_eq!(state.lock().unwrap().mouse, [slot.0, slot.1]);
            assert_eq!(game.slot_at(&moved, slot.0, slot.1), Some(9));
            let background = moved.background_end;
            assert_eq!(background, still.background_end);
            assert!(background >= 6, "the dark gradient");
            assert_eq!(moved.vertices.len(), still.vertices.len());
            for (i, (a, b)) in still.vertices.iter().zip(&moved.vertices).enumerate() {
                let [dx, dy] = if i < background { [0.0; 2] } else { offset };
                let at = [a.pos[0] + dx, a.pos[1] + dy];
                assert!(
                    (at[0] - b.pos[0]).abs() < 1e-3 && (at[1] - b.pos[1]).abs() < 1e-3,
                    "{i}: {:?} {:?}",
                    a.pos,
                    b.pos
                );
            }
            // The pointer keeps its place on the window when the screen comes to rest, and a
            // value that is no number moves nothing.
            state.lock().unwrap().offset = [f32::NAN, 0.0];
            let rest = game.hud_layers(SIZE);
            assert_eq!(game.cursor, (slot.0 + 5.0, slot.1 - 24.0));
            assert_eq!(
                rest.vertices[background].pos,
                still.vertices[background].pos
            );
            let heard = std::mem::take(&mut state.lock().unwrap().screens);
            assert_eq!(heard, ["inventory"; 3], "once a frame");
        });
    });
}

