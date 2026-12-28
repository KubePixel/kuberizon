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

/// What it answers, and the screens and rectangles it heard.
#[derive(Default)]
struct Turn {
    pose: Option<[f32; 6]>,
    alpha: f32,
    background: f32,
    heard: Vec<(String, [f32; 4])>,
}
struct Opening(Arc<Mutex<Turn>>);

#[mod_api::__subscriptions]
impl Hooks for Opening {
    fn screen_transform(&self, _: &dyn ClientHost, event: &mut mod_api::ScreenTransformEvent<'_>) {
        let mut turn = self.0.lock().unwrap();
        turn.heard.push((event.screen.to_owned(), event.rect));
        if let Some(pose) = turn.pose {
            *event.pose = pose;
            event.alpha = turn.alpha;
            event.background_alpha = turn.background;
        }
    }
}

/// `screen_transform` poses the screen about its panel's centre and fades it, its background by
/// itself, and leaves the mouse.
#[test]
#[ignore = "daily"]
fn a_mod_poses_and_fades_the_open_screen() {
    let turn: Arc<Mutex<Turn>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "opening",
        Box::new(Opening(turn.clone())),
    )];
    mod_platform::testing::with_mods(mods.into(), || {
        with_client_game(|game| {
            game.title = None;
            game.ui.hide_gui = true;
            game.screen = Screen::Playing;
            game.hud_layers(SIZE);
            assert!(turn.lock().unwrap().heard.is_empty(), "no screen");
            game.screen = Screen::Inventory;
            game.inventory[9] = Some(ItemStack::new("minecraft:stone", 5));
            game.move_cursor((5.0, 6.0));
            let still = game.hud_layers(SIZE);
            {
                let mut turn = turn.lock().unwrap();
                let panel = [72.0, 37.0, 176.0, 166.0];
                assert_eq!(turn.heard, [("inventory".to_owned(), panel)]);
                turn.pose = Some([0.5, 0.0, 0.0, 0.0, 0.5, 20.0]);
                (turn.alpha, turn.background) = (0.5, 0.25);
            }
            let posed = game.hud_layers(SIZE);
            assert_eq!(game.cursor, (5.0, 6.0));
            assert_eq!(posed.vertices.len(), still.vertices.len());
            let first = still.blur_at as usize;
            assert!(first < still.background_end);
            for (i, (a, b)) in still.vertices.iter().zip(&posed.vertices).enumerate() {
                let (at, strength) = if i < first {
                    (a.pos, 1.0)
                } else if i < still.background_end {
                    (a.pos, 0.25)
                } else {
                    let [x, y] = a.pos;
                    let at = [160.0 + (x - 160.0) * 0.5, 140.0 + (y - 120.0) * 0.5];
                    (at, 0.5)
                };
                assert!(
                    (at[0] - b.pos[0]).abs() < 1e-3 && (at[1] - b.pos[1]).abs() < 1e-3,
                    "{i}: {at:?} {:?}",
                    b.pos
                );
                let alpha = (a.color >> 24) as f32 * strength;
                assert!((alpha - (b.color >> 24) as f32).abs() <= 1.0, "{i}");
            }
        });
    });
}

/// The textures it heard, what it answers for the inventory's, and whether it gives [`BUTTON`]
/// its own too.
struct Painter(Arc<Mutex<(Vec<String>, Option<String>, bool)>>);

#[mod_api::__subscriptions]
impl Hooks for Painter {
    fn screen_texture(&self, _: &dyn ClientHost, event: &mut ScreenTextureEvent<'_>) {
        let mut state = self.0.lock().unwrap();
        state.0.push(event.texture.to_owned());
        if event.texture == PANEL {
            *event.replacement = state.1.clone();
        } else if event.texture == BUTTON && state.2 {
            *event.replacement = Some("painter:panel".to_owned());
        }
    }
}
const PANEL: &str = "gui/container/inventory";
/// The recipe book's button, 20 by 18, a sprite on the panel.
const BUTTON: &str = "gui/sprites/recipe_book/button";

/// `InventoryScreen.extractBackground`: blit(INVENTORY_LOCATION, leftPos, topPos, 0, 0, 176, 166,
/// 256, 256). The same part of the mod's texture draws at the same place, whatever its size.
#[test]
#[ignore = "daily"]
fn a_mod_gives_a_stock_screen_another_texture() {
    let state = Arc::<Mutex<(Vec<String>, Option<String>, bool)>>::default();
    let mods = vec![mod_api::ModEntry::new(
        "painter",
        Box::new(Painter(state.clone())),
    )];
    mod_platform::testing::with_mods(mods.into(), || {
        with_client_game(|game| {
            let id = mod_api::Identifier::parse("painter:panel").unwrap();
            let red = [200, 0, 0, 255].repeat(512 * 512);
            game.dynamic_textures
                .create(&mut game.gui.atlas, Some("painter"), &id, [512, 512], &red)
                .unwrap();
            game.title = None;
            game.ui.hide_gui = true;
            game.screen = Screen::Inventory;
            // The GUI box and the part of `sprite` its quads cover, in 256ths.
            let mut covered = |answer: Option<&str>, sprite: &str| {
                state.lock().unwrap().1 = answer.map(str::to_owned);
                let batch = game.hud_layers(SIZE);
                let r = game.gui.atlas.sprites[sprite];
                let e = 1e-6;
                let mut to = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                let mut part = to;
                for v in &batch.vertices {
                    let [u, v_] = v.uv;
                    if !(r.u0 - e..=r.u1 + e).contains(&u) || !(r.v0 - e..=r.v1 + e).contains(&v_) {
                        continue;
                    }
                    let texel = [
                        (u - r.u0) / (r.u1 - r.u0) * 256.0,
                        (v_ - r.v0) / (r.v1 - r.v0) * 256.0,
                    ];
                    for k in 0..2 {
                        to[k] = to[k].min(v.pos[k]);
                        to[k + 2] = to[k + 2].max(v.pos[k]);
                        part[k] = part[k].min(texel[k]);
                        part[k + 2] = part[k + 2].max(texel[k]);
                    }
                }
                (to != [f32::MAX, f32::MAX, f32::MIN, f32::MIN])
                    .then(|| (to.map(f32::round), part.map(f32::round)))
            };
            let place = [72.0, 37.0, 248.0, 203.0];
            let panel = Some((place, [0.0, 0.0, 176.0, 166.0]));
            assert_eq!(covered(None, PANEL), panel);
            assert_eq!(covered(None, "painter:panel"), None);
            assert_eq!(covered(Some("painter:panel"), "painter:panel"), panel);
            assert_eq!(covered(Some("painter:panel"), PANEL), None);
            assert_eq!(
                covered(Some("painter:none"), PANEL),
                panel,
                "not in the atlas"
            );
            // `ImageButton.extractWidgetRenderState`: blitSprite over its 20 by 18, whole.
            let whole = |b: [f32; 4], part| Some((b, part));
            let (at, _) = covered(None, BUTTON).expect("the button draws");
            assert_eq!([at[2] - at[0], at[3] - at[1]], [20.0, 18.0]);
            state.lock().unwrap().2 = true;
            assert_eq!(covered(None, BUTTON), None);
            assert_eq!(
                covered(None, "painter:panel"),
                whole(at, [0.0, 0.0, 256.0, 256.0])
            );
            // Each corner keeps its place in the texture: no other shape of the screen took one.
            let batch = game.hud_layers(SIZE);
            let r = game.gui.atlas.sprites["painter:panel"];
            let mut corners = 0;
            for v in batch
                .vertices
                .iter()
                .filter(|v| (r.u0..=r.u1).contains(&v.uv[0]) && (r.v0..=r.v1).contains(&v.uv[1]))
            {
                corners += 1;
                let u = at[0] + (v.uv[0] - r.u0) / (r.u1 - r.u0) * 20.0;
                let y = at[1] + (v.uv[1] - r.v0) / (r.v1 - r.v0) * 18.0;
                assert!(
                    (u - v.pos[0]).abs() < 0.01 && (y - v.pos[1]).abs() < 0.01,
                    "{:?}",
                    v.pos
                );
            }
            assert_eq!(corners, 6, "two triangles");
            let heard = &state.lock().unwrap().0;
            for name in [PANEL, BUTTON] {
                let times = heard.iter().filter(|heard| *heard == name).count();
                assert_eq!(times, 9, "{name} once a frame, of nine");
            }
        });
    });
}

/// What `widget_draw` was asked: the kind, number, label, box and whether it is the open tab.
type Asked = Vec<(mod_api::WidgetKind, u64, String, [f32; 4], bool)>;
struct Pieces(Arc<Mutex<Asked>>);
#[mod_api::__subscriptions]
impl Hooks for Pieces {
    fn widget_draw(&self, event: &mut mod_api::WidgetDrawEvent<'_>) {
        let label = event.label.to_owned();
        let asked = (event.kind, event.widget, label, event.rect, event.selected);
        self.0.lock().unwrap().push(asked);
        if event.kind == mod_api::WidgetKind::Row {
            (event.pose[5], event.alpha) = (9.0, 0.0);
        }
    }
}

/// `widget_draw` on the game's own screens: each has its list once, before its rows, which stay
/// inside it, and one open tab.
#[test]
#[ignore = "daily"]
fn a_mod_hears_of_the_tabs_and_lists_of_the_games_screens() {
    use mod_api::WidgetKind::{List, Row, Tab};
    let asked: Arc<Mutex<Asked>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "pieces",
        Box::new(Pieces(asked.clone())),
    )];
    mod_platform::testing::with_mods(mods.into(), || {
        with_client_game(|game| {
            let mut frames = 1 << 40;
            let mut draw = |game: &mut Game<'_>, draw: fn(&mut Game<'_>, &mut HudBatch)| {
                let mut batch = HudBatch::scratch([480, 240]);
                draw(game, &mut batch);
                frames += 1;
                horizon_client::widgets::end_frame(frames);
                let faded = batch.vertices.iter().filter(|v| v.color >> 24 == 0);
                let faded: Vec<_> = faded.map(|v| v.pos[1]).collect();
                (std::mem::take(&mut *asked.lock().unwrap()), faded)
            };
            let check = |(asked, faded): (Asked, Vec<f32>), tabs: usize| {
                let at = |kind| asked.iter().position(|a| a.0 == kind);
                assert_eq!(asked.iter().filter(|a| a.0 == List).count(), 1);
                assert!(at(List) < at(Row), "{asked:?}");
                let [_, top, _, h] = asked[at(List).unwrap()].3;
                assert!(faded.len() > 20, "{}", faded.len());
                for y in faded {
                    assert!((top..=top + h).contains(&y), "{y} of {top} + {h}");
                }
                let rows: Vec<_> = asked.iter().filter(|a| a.0 == Row).collect();
                assert!(rows.windows(2).all(|r| r[0].1 + 1 == r[1].1), "{rows:?}");
                let open: Vec<_> = asked.iter().filter(|a| a.0 == Tab).map(|a| a.4).collect();
                assert_eq!(open.len(), tabs);
                assert_eq!(open.iter().filter(|o| **o).count(), tabs.min(1));
                rows.iter().map(|r| r.2.clone()).collect::<Vec<_>>()
            };
            game.stats.loaded = true;
            game.award_stat("used", "minecraft:stone", 3);
            game.award_stat("killed", "minecraft:pig", 2);
            for tab in 0..3 {
                game.stats_ui.tab = tab;
                let rows = check(draw(game, |g, b| g.draw_stats(b)), 3);
                match tab {
                    0 => assert!(rows.len() > 5),
                    1 => assert_eq!(rows, ["", "minecraft:stone"]),
                    _ => assert_eq!(rows.len(), 1),
                }
            }
            check(draw(game, |g, b| g.draw_social_screen(b)), 0);

            game.open_advancements(false);
            let (asked, _) = draw(game, |g, b| g.draw_advancements(b));
            let tabs: Vec<_> = asked.iter().filter(|a| a.0 == Tab).collect();
            // The single root of a fresh client's tree draws no tabs.
            assert_eq!(tabs.iter().filter(|t| t.4).count(), tabs.len().min(1));
            assert!(tabs.iter().all(|t| !t.2.is_empty()));
        });
    });
}
