#![cfg(test)]
//! `text_field_draw`: a mod is told of each text field the screen drew, draws it itself and
//! takes the stock drawing out.
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::{hud::HudBatch, ui::EditBox};
use mod_api::{ClientHost, Flow, Hooks, ModEntry, TextFieldDrawEvent};
use std::sync::{Arc, Mutex};

type Seen = Arc<Mutex<Vec<(u64, String, usize, usize, bool)>>>;

struct Animate(Seen);

#[mod_api::__subscriptions]
impl Hooks for Animate {
    fn text_field_draw(&self, _: &dyn ClientHost, event: &mut TextFieldDrawEvent<'_>) -> Flow {
        let field = event.field;
        self.0.lock().unwrap().push((
            event.id,
            field.value.clone(),
            field.cursor,
            event.layout.edges.len(),
            field.focused,
        ));
        event
            .draw
            .fill([field.rect[0], field.rect[1], 4.0, 4.0], 0xFF23ABCD);
        if field.value == "keep" {
            Flow::Continue
        } else {
            Flow::Cancel
        }
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_redraws_a_vanilla_text_field_and_cancels_the_stock_drawing() {
    let seen = Seen::default();
    let mods: mod_api::Mods = vec![ModEntry::new("typing", Box::new(Animate(seen.clone())))].into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        with_client_game(|game| {
            let mut batch = HudBatch::scratch([640, 480]);
            let field = |value: &str| {
                let mut e = EditBox::new(10.0, 20.0, 200.0, 20.0);
                e.set_value(value);
                e.message = "Search".into();
                e
            };
            let (mut cancelled, mut kept) = (field("hi"), field("keep"));
            game.record_text_fields();
            cancelled.draw_with_caret(&mut batch, &game.gui.atlas, None, true);
            let split = batch.vertices.len();
            kept.draw_with_caret(&mut batch, &game.gui.atlas, None, true);
            let stock = batch.vertices.clone();
            game.text_fields_drawn(&mut batch);
            // The cancelled field's stock quads collapse; the kept one's stay; both got the
            // mod's own quad after the screen.
            assert!(split > 0 && stock.len() > split);
            assert!(batch.vertices[..split].iter().all(|v| v.pos == [0.0, 0.0]));
            let pos =
                |v: &[horizon_client::hud::HudVertex]| v.iter().map(|v| v.pos).collect::<Vec<_>>();
            assert_eq!(
                pos(&batch.vertices[split..stock.len()]),
                pos(&stock[split..])
            );
            assert!(batch.vertices.len() > stock.len());
            let id = |n| horizon_client::ui::text_field_id("Search", n);
            assert_eq!(
                *seen.lock().unwrap(),
                [
                    (id(0), "hi".to_owned(), 2, 3, true),
                    (id(1), "keep".to_owned(), 4, 5, true)
                ]
            );
            // Nothing is recorded until the next screen draw asks again.
            batch.vertices.clear();
            cancelled.draw_with_caret(&mut batch, &game.gui.atlas, None, true);
            game.text_fields_drawn(&mut batch);
            assert_eq!(seen.lock().unwrap().len(), 2);
        });
    });
}
