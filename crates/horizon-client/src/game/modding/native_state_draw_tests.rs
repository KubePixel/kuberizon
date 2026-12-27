//! `mul_pose` and `block_state` of a block-entity draw, and `text_background_color`.
use super::{
    Game, host::draw::GameBlockEntityDrawContext, native_block_entity_draw::BlockEntityDraw,
};
use glam::{Mat4, Vec3};
use horizon_client::mesher::Vertex;
use mod_api::BlockEntityDrawContext;

/// What `draw` adds, in full light at the origin.
fn drawn(
    game: &Game<'_>,
    draw: impl FnOnce(&mut GameBlockEntityDrawContext<'_, '_>),
) -> Vec<Vertex> {
    let mut surface = BlockEntityDraw::posed(
        1.0,
        0,
        crate::block_entity_render::vertex_light(0xF0),
        [0; 3],
        Mat4::IDENTITY,
        (Vec3::Y, Vec3::Y),
        Vec::new(),
    );
    draw(&mut GameBlockEntityDrawContext::new(game, &mut surface));
    surface.into_vertices()
}

/// `PoseStack.mulPose(Matrix4fc)`: what is drawn after goes through the matrix first, then the pose
/// there was. A number that is not finite moves nothing.
#[test]
#[ignore = "daily"]
fn a_mod_multiplies_the_pose_by_a_matrix() {
    super::native_entity_refs::tests::with_client_game(|game| {
        let corners = [[0.0; 3], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
        let out = drawn(game, |cx| {
            cx.translate([5.0, 0.0, 0.0]);
            // x leans by half of y, and all is twice as deep.
            let lean = [1.0, 0.5, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 2.0, 3.0];
            assert!(cx.mul_pose(lean));
            let mut wrong = lean;
            wrong[3] = f32::INFINITY;
            assert!(!cx.mul_pose(wrong));
            cx.quad("block/stone", corners, [0.0, 0.0, 16.0, 16.0], 0xFF_FFFF);
        });
        let at: Vec<_> = out.iter().map(|v| v.pos).collect();
        assert_eq!(
            at,
            [
                [5.0, 0.0, 3.0],
                [5.5, 1.0, 3.0],
                [6.5, 1.0, 3.0],
                [6.0, 0.0, 3.0]
            ]
        );
    });
}

/// `BlockRenderDispatcher.renderSingleBlock`: grass is six faces and four overlays, in the colour of
/// the place; a chest is drawn by its block-entity renderer; air is nothing.
#[test]
#[ignore = "daily"]
fn a_mod_draws_a_block_whole_by_its_state() {
    super::native_entity_refs::tests::with_client_game(|game| {
        let state = |name: &str| -> mod_api::BlockState {
            let state = game.pack.assets.registry.default_state(name).unwrap();
            crate::game::api_values::TryIntoApi::try_into_api(&state).unwrap()
        };
        let whole = |name: &str, pos| {
            let state = state(name);
            drawn(game, |cx| assert!(cx.block_state(state, pos), "{name}"))
        };
        assert_eq!(whole("minecraft:stone", None).len(), 6 * 4);
        let grass = whole("minecraft:grass_block", Some([0, 64, 0]));
        assert_eq!(grass.len(), 10 * 4);
        let grey = |v: &&Vertex| {
            let [r, g, b, _] = v.color.to_le_bytes();
            r == g && g == b
        };
        // The bottom and the four plain sides have no tint.
        assert_eq!(grass.iter().filter(grey).count(), 5 * 4);
        let r = game.gui.atlas.sprites["entity/chest/normal"];
        let chest = whole("minecraft:chest", None);
        assert!(chest.iter().all(|v| (r.u0..=r.u1).contains(&v.uv[0])));
        // ChestModel: bottom, lid and lock, a box each.
        assert_eq!(chest.len(), 3 * 6 * 4);
        let air = state("minecraft:air");
        assert!(drawn(game, |cx| assert!(!cx.block_state(air, None))).is_empty());
    });
}

/// `Options.getBackgroundColor`: `(int)(getBackgroundOpacity(f) * 255) << 24`, the asked opacity
/// while text backgrounds are for the chat only, the player's own (0.5) when they are everywhere.
#[test]
#[ignore = "daily"]
fn a_mod_reads_the_backdrop_behind_text() {
    super::native_entity_refs::tests::with_client_game(|game| {
        let key = "backgroundForChatOnly";
        let set = |game: &mut Game<'_>, on| {
            let value = horizon_client::options_file::V::Bool(on);
            game.settings.file.set(key, value);
        };
        set(game, true);
        assert_eq!(game.text_background_color(0.0), 0);
        assert_eq!(game.text_background_color(0.25), 0x3F00_0000);
        set(game, false);
        game.settings.text_background_opacity = 0.5;
        assert_eq!(game.text_background_color(0.0), 0x7F00_0000);
    });
}
