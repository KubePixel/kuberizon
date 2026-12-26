//! A client mod's dynamic textures through the game (#11138): with a native mod loaded and no
//! mixin, an image the mod creates draws under its id on the real HUD pipeline from the next
//! frame's patches, with no resource reload, goes up again for a new renderer, and lasts until
//! the mod frees it.
use horizon_client::{gfx::entity_pixel_test::render_hud, hud::HudBatch};
use mod_api::{
    DynamicTextureError, Hooks, Identifier, ModEntry,
    content::crash::{ModCall, ModGuard},
};
use mod_platform::testing::with_mods;

const SIZE: [u32; 2] = [64, 64];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// A mod with no hook and no mixin: it only uses the API.
struct ApiOnly;

#[mod_api::__subscriptions]
impl Hooks for ApiOnly {}

fn in_mod(id: &'static str) -> ModGuard {
    mod_platform::content::crash::enter_native_mod(ModCall {
        id,
        hook: "client_tick_post",
        part: None,
    })
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [u8; 4] {
    pixels[((y * SIZE[0] + x) * 4) as usize..][..4]
        .try_into()
        .unwrap()
}

#[test]
#[ignore = "daily"]
fn a_mods_dynamic_texture_draws_under_its_id_until_it_is_freed() {
    let mods = vec![ModEntry::new("api-only", Box::new(ApiOnly))];
    with_mods(mods.into(), || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let (id, name) = (
                Identifier::parse("api-only:emoji/green").unwrap(),
                "api-only:emoji/green",
            );
            let rgba = GREEN.repeat(16 * 16);
            assert_eq!(
                game.create_dynamic_texture(&id, 16, 16, &rgba),
                Err(DynamicTextureError::NotOwned),
                "outside a mod's call no mod owns the id"
            );
            let _call = in_mod("api-only");
            game.create_dynamic_texture(&id, 16, 16, &rgba).unwrap();
            let mut batch = HudBatch::scratch(SIZE);
            game.dynamic_textures
                .patches(&mut game.gui.atlas, &mut batch.patches);
            let (src, dst) = ([0.0, 0.0, 16.0, 16.0], [16.0, 16.0, 32.0, 32.0]);
            assert!(game.native_sprite(&mut batch, name, src, dst, None));
            let pixels = render_hud(&batch, &game.gui.atlas, SIZE).expect("software Vulkan draw");
            assert_eq!(pixel(&pixels, 32, 32), GREEN, "the mod's image");
            assert_eq!(pixel(&pixels, 4, 4), BLACK, "outside the sprite");
            // A new renderer's atlas texture holds only the packed pixels: the image goes up
            // again with the next frame.
            game.forget_atlas_slots();
            let mut again = Vec::new();
            game.dynamic_textures
                .patches(&mut game.gui.atlas, &mut again);
            assert_eq!(again.len(), 1, "a new renderer gets the image again");
            game.free_dynamic_texture(&id).unwrap();
            let mut batch = HudBatch::scratch(SIZE);
            assert!(!game.native_sprite(&mut batch, name, src, dst, None));
        });
    });
}

/// The same images as translucent quads in the world: a small one from its place in the atlas, one
/// of 2048 x 2048 from a texture of its own, which the frame uploads and a screen draws too.
#[test]
#[ignore = "daily"]
fn a_mods_dynamic_textures_draw_in_the_world() {
    use crate::game::host::draw::GameWorldDrawContext;
    use horizon_client::world_geometry::WorldGeometry;
    use mod_api::{LightCoords, PipelineQuad, WorldDrawContext};
    let mods = vec![ModEntry::new("api-only", Box::new(ApiOnly))];
    with_mods(mods.into(), || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            let (small, large) = ("api-only:small", "api-only:large");
            let id = |name| Identifier::parse(name).unwrap();
            {
                let _call = in_mod("api-only");
                game.create_dynamic_texture(&id(small), 16, 16, &GREEN.repeat(256))
                    .unwrap();
                game.create_dynamic_texture(&id(large), 2048, 2048, &GREEN.repeat(2048 * 2048))
                    .unwrap();
            }
            let corners = [
                [10.0, 65.0, 0.0],
                [10.0, 64.0, 0.0],
                [11.0, 64.0, 0.0],
                [11.0, 65.0, 0.0],
            ];
            // The left half of the image; past its edge the coordinate stays at it.
            let uv = [[0.0, 0.0], [0.0, 2.0], [0.5, 2.0], [0.5, 0.0]];
            let quad = PipelineQuad::new(corners, uv, 0x80FF_0000);
            let light = LightCoords::FULL_BRIGHT;
            let mut draw = WorldGeometry::default();
            draw.reset([10.0, 64.0, 5.0], glam::Mat4::IDENTITY, [0.0; 2]);
            let ask = |draw: &mut WorldGeometry, name: &str, quads: &[PipelineQuad]| {
                GameWorldDrawContext::new(game, draw).textured_quads(name, quads, light)
            };
            assert!(ask(&mut draw, small, &[quad]));
            assert!(
                !ask(&mut draw, large, &[quad]),
                "no upload in a picture on a screen"
            );
            draw.take_block_entities_from_now();
            assert!(ask(&mut draw, large, &[quad; 2]));
            assert!(ask(&mut draw, large, &[quad]));
            assert!(!ask(&mut draw, "api-only:none", &[quad]));
            let mut far = quad;
            far.corners[0][0] = f64::NAN;
            assert!(!ask(&mut draw, large, &[quad, far]), "refused whole");
            assert!(
                !ask(&mut draw, large, &[quad; 4096]),
                "past the view's quads"
            );
            assert_eq!(draw.usage().quads, 4);
            let r = game.gui.atlas.sprites[small];
            let batch = draw.batch();
            let got: Vec<_> = batch.quads.iter().map(|v| (v.pos, v.uv, v.color)).collect();
            let middle = r.u0 + (r.u1 - r.u0) * 0.5;
            // ARGB 80 FF 00 00, stored ABGR.
            assert_eq!(
                got,
                [
                    ([0.0, 1.0, -5.0], [r.u0, r.v0], 0x8000_00FF),
                    ([0.0, 0.0, -5.0], [r.u0, r.v1], 0x8000_00FF),
                    ([1.0, 0.0, -5.0], [middle, r.v1], 0x8000_00FF),
                    ([1.0, 1.0, -5.0], [middle, r.v0], 0x8000_00FF),
                ]
            );
            assert_eq!(batch.images.len(), 12);
            assert_eq!(batch.images[2].uv, [0.5, 1.0]);
            assert_eq!(batch.image_runs.len(), 1, "one image and stage, one draw");
            assert_eq!(batch.image_runs[0].quads, 3);
            assert_eq!(draw.images().len(), 1);
            let mut hud = HudBatch::scratch(SIZE);
            let src = [0.0, 0.0, 2048.0, 2048.0];
            assert!(game.native_sprite(&mut hud, large, src, [0.0, 0.0, 8.0, 8.0], None));
            assert_eq!(hud.pictures[0].id(), batch.image_runs[0].id);
            let _call = in_mod("api-only");
            game.free_dynamic_texture(&id(large)).unwrap();
            assert!(!game.native_sprite(&mut hud, large, src, [0.0, 0.0, 8.0, 8.0], None));
        });
    });
}
