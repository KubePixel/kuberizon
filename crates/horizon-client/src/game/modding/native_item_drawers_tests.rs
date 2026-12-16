//! `SpecialModelRenderers::register_drawer`: a mod's special item drawer is asked wherever the
//! game draws an item whose model names its type, with the display context of that draw, and
//! what it draws reaches the context's own sink.
use super::native_entity_refs::tests::with_game;
use crate::game::Game;
use glam::Mat4;
use horizon_assets::item_model::{ClientItem, DisplayContext, register_special_model_types};
use horizon_client::{
    hud::{GuiScale, HudBatch},
    item_render::ItemQuad,
    items::ItemStack,
    mesher::Vertex,
};
use mod_api::{BlockEntityDrawContext, ItemDisplayContext, SpecialItemDrawer};
use std::sync::{Arc, Mutex};

/// What the drawer was asked: the display context, the partial tick, the age and the stack count.
static ASKED: Mutex<Vec<(ItemDisplayContext, f32, f32, u32)>> = Mutex::new(Vec::new());
/// The count at which the drawer fails.
const BAD: u32 = 13;
const SPRITE: &str = "test/geo";

/// Draws one quad of the test sprite, and a cube of it; refuses a stack of [`BAD`].
struct Geo;
impl SpecialItemDrawer for Geo {
    fn submit(
        &self,
        stack: &mod_api::ItemStack,
        display: ItemDisplayContext,
        partial: f32,
        age: f32,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        ASKED
            .lock()
            .unwrap()
            .push((display, partial, age, stack.count()));
        if stack.count() == BAD {
            return Err("unlucky".into());
        }
        let corners = [
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        assert!(draw.quad(SPRITE, corners, [0.0, 0.0, 16.0, 16.0], 0x00FF_8800));
        Ok(())
    }
}

fn asked() -> Vec<(ItemDisplayContext, f32, f32, u32)> {
    std::mem::take(&mut *ASKED.lock().unwrap())
}

/// Makes `game`'s stick a `minecraft:special` model of the code-drawn type `test:geo`.
fn install_geo_stick(game: &mut Game<'_>) {
    register_special_model_types(vec!["test:geo".into()]);
    assert!(super::native_special_renderers::register(
        Vec::new(),
        vec![("test:geo".into(), Arc::new(Geo))],
        &["test:geo".into()],
    ));
    game.gui.atlas.sprites.insert(
        SPRITE.into(),
        horizon_client::hud::Rect {
            u0: 0.25,
            v0: 0.25,
            u1: 0.5,
            v1: 0.5,
            w: 16,
            h: 16,
        },
    );
    let definition = ClientItem::from_json(
        r#"{"model":{"type":"minecraft:special","base":"minecraft:item/stick","model":{"type":"test:geo"}}}"#,
    )
    .unwrap();
    Arc::get_mut(&mut game.pack.item_renderer)
        .expect("the game's item renderer is shared")
        .models
        .definitions
        .insert("minecraft:stick".into(), definition);
}

fn stick(count: u32) -> ItemStack {
    ItemStack::new("minecraft:stick", count)
}

#[test]
#[ignore = "daily"]
fn a_registered_drawer_is_asked_in_the_gui_and_every_hand_with_the_display_context() {
    crate::game::in_own_process(
        "game::native_item_drawers_tests::a_registered_drawer_is_asked_in_the_gui_and_every_hand_with_the_display_context",
        a_registered_drawer_is_asked_in_the_gui_and_every_hand_with_the_display_context_isolated,
    );
}

fn a_registered_drawer_is_asked_in_the_gui_and_every_hand_with_the_display_context_isolated() {
    with_game(|game| {
        install_geo_stick(game);
        // A GUI slot: the drawer is asked in `Gui`, and its quad is on the screen's batch.
        let mut batch = HudBatch::new(
            [640, 480],
            GuiScale {
                requested: 1,
                unicode: false,
            },
        );
        game.draw_item_model(&mut batch, &stick(3), 8.0, 8.0);
        let gui = asked();
        assert_eq!(gui.len(), 1, "{gui:?}");
        assert_eq!((gui[0].0, gui[0].3), (ItemDisplayContext::Gui, 3));
        assert!(gui[0].1 >= 0.0 && gui[0].1 <= 1.0 && gui[0].2.is_finite());
        assert!(
            !batch.vertices.is_empty(),
            "the drawer's quad reached the GUI"
        );
        // Each world context the game submits items in: its display context comes through,
        // under the pose the draw gives, and the quad arrives as four vertices.
        for (display, api) in [
            (
                DisplayContext::FirstPersonRightHand,
                ItemDisplayContext::FirstPersonRightHand,
            ),
            (
                DisplayContext::FirstPersonLeftHand,
                ItemDisplayContext::FirstPersonLeftHand,
            ),
            (
                DisplayContext::ThirdPersonRightHand,
                ItemDisplayContext::ThirdPersonRightHand,
            ),
            (
                DisplayContext::ThirdPersonLeftHand,
                ItemDisplayContext::ThirdPersonLeftHand,
            ),
            (DisplayContext::Ground, ItemDisplayContext::Ground),
            (DisplayContext::Fixed, ItemDisplayContext::Fixed),
            (DisplayContext::Head, ItemDisplayContext::Head),
            (DisplayContext::OnShelf, ItemDisplayContext::OnShelf),
        ] {
            let state = game.resolve_item(&stick(2), display, None, 0);
            assert_eq!(state.layers.len(), 1, "{display:?}");
            let mut vertices: Vec<Vertex> = Vec::new();
            game.submit_item_world(
                &state,
                Mat4::from_translation(glam::Vec3::new(1.0, 2.0, 3.0)),
                0xF0_00F0,
                &mut vertices,
            );
            let drawn = asked();
            assert_eq!(drawn.len(), 1, "{display:?}: {drawn:?}");
            assert_eq!((drawn[0].0, drawn[0].3), (api, 2));
            assert_eq!(vertices.len(), 4, "{display:?}");
            assert!(
                vertices
                    .iter()
                    .all(|v| v.pos[2] >= 3.0 - 0.5 && v.pos[0] >= 1.0 - 0.5)
            );
        }
        // Into any sink: the quads carry the sprite's atlas rectangle and the layer's pose.
        let state = game.resolve_item(&stick(2), DisplayContext::Fixed, None, 0);
        let mut quads: Vec<ItemQuad> = Vec::new();
        state.submit(
            &game.pack.item_renderer,
            &game.gui.atlas.sprites,
            &game.item_host(),
            Mat4::IDENTITY,
            &mut quads,
        );
        assert_eq!(quads.len(), 1);
        assert_eq!(quads[0].uv[0], [0.25, 0.25]);
        assert_eq!(quads[0].color, 0xFFFF_8800);
        asked();
    });
}

#[test]
#[ignore = "daily"]
fn a_drawer_that_fails_is_asked_no_more_and_its_items_draw_nothing() {
    crate::game::in_own_process(
        "game::native_item_drawers_tests::a_drawer_that_fails_is_asked_no_more_and_its_items_draw_nothing",
        a_drawer_that_fails_is_asked_no_more_and_its_items_draw_nothing_isolated,
    );
}

fn a_drawer_that_fails_is_asked_no_more_and_its_items_draw_nothing_isolated() {
    with_game(|game| {
        install_geo_stick(game);
        let draw = |game: &Game<'_>, count| {
            let state = game.resolve_item(&stick(count), DisplayContext::Ground, None, 0);
            let mut vertices: Vec<Vertex> = Vec::new();
            game.submit_item_world(&state, Mat4::IDENTITY, 0xF0_00F0, &mut vertices);
            vertices.len()
        };
        assert_eq!(draw(game, 1), 4);
        assert_eq!(draw(game, BAD), 0);
        assert_eq!(asked().len(), 2);
        // Asked no more until resources reload: even a good stack draws nothing now.
        assert_eq!(draw(game, 1), 0);
        assert!(asked().is_empty());
        super::native_special_renderers::reload();
        assert_eq!(draw(game, 1), 4);
    });
}

/// `getModelBoundingBox` as the block entity draw context reads it: the box of the item state
/// `item` would draw, in that display transform; none for an item with no model.
#[test]
#[ignore = "daily"]
fn item_bounds_tell_a_block_item_from_a_flat_one() {
    with_game(|game| {
        for (id, display) in [
            ("minecraft:stone", DisplayContext::Gui),
            ("minecraft:torch", DisplayContext::Ground),
        ] {
            let stack = ItemStack::new(id, 1);
            let (lo, hi) = game.resolve_item(&stack, display, None, 0).bounding_box();
            assert_eq!(
                game.native_draw_item_bounds(&stack, display),
                Some([lo.to_array(), hi.to_array()]),
                "{id}"
            );
        }
        assert_eq!(
            game.native_draw_item_bounds(&ItemStack::new("minecraft:air", 1), DisplayContext::Gui),
            None
        );
    });
}
