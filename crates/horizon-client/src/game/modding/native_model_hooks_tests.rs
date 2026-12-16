//! The client's model draw hooks on the game's own renderers: `render_entity_models` changes a
//! mob's model draws (`SubmitNodeCollection.submitModel`), `replace_layer_definitions` puts a
//! mod's layer in the vanilla model set (`EntityModelSet.vanilla`), and
//! `vanilla_block_entity_submit` draws over or in place of a vanilla block entity
//! (`BlockEntityRenderer.submit`). Without an answer, every draw stays as it was.
use super::Game;
use horizon_client::{mesher::Vertex, mobs::Mob};
use mod_api::{
    Hooks, ModelRenderType, RenderEntityModelsEvent, ReplaceLayerDefinitionsEvent,
    VanillaBlockEntitySubmitEvent,
};
use std::sync::{Arc, Mutex};

/// What the mod does, and what it was told.
#[derive(Default)]
struct Wish {
    /// Per model index: the texture, colour, render type, emissive sprite and cancel to set.
    models: Vec<(
        usize,
        Option<&'static str>,
        Option<u32>,
        Option<ModelRenderType>,
        Option<&'static str>,
        bool,
    )>,
    /// What `render_entity_models` was told: (entity, kind, [(layer, texture, render type)]).
    asked: Vec<(u32, String, Vec<(String, String, ModelRenderType)>)>,
    /// Whether `vanilla_block_entity_submit` adds a quad, and cancels.
    block_quad: bool,
    block_cancel: bool,
    /// The blocks `vanilla_block_entity_submit` was asked about.
    blocks: Vec<([i32; 3], String)>,
    /// Whether `replace_layer_definitions` replaces the zombie's main layer.
    replace_zombie: bool,
    /// Whether `block_entity_pose` lifts the block entity at 5 64 5 by a block and turns it a
    /// quarter about y.
    lift: bool,
}

struct Models(Arc<Mutex<Wish>>);

#[mod_api::__subscriptions]
impl Hooks for Models {
    fn render_entity_models(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut RenderEntityModelsEvent<'_>,
    ) {
        let mut wish = self.0.lock().unwrap();
        let seen = event
            .models
            .iter()
            .map(|m| (m.layer.clone(), m.texture.clone(), m.render_type))
            .collect();
        wish.asked.push((event.entity, event.kind.to_owned(), seen));
        for &(i, texture, color, render_type, emissive, cancel) in &wish.models {
            let Some(model) = event.models.get_mut(i) else {
                continue;
            };
            if let Some(texture) = texture {
                model.texture = texture.into();
            }
            if let Some(color) = color {
                model.color = color;
            }
            if let Some(render_type) = render_type {
                model.render_type = render_type;
            }
            model.emissive = emissive.map(Into::into);
            model.canceled = cancel;
        }
    }
    fn block_entity_pose(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::BlockEntityPoseEvent<'_>,
    ) {
        if self.0.lock().unwrap().lift && event.pos == [5, 64, 5] {
            // Row-major 3x4: x' = z, z' = 1 - x (a quarter turn about the block's west edge
            // moved back over it), y' = y + 1.
            *event.pose = [0., 0., 1., 0., 0., 1., 0., 1., -1., 0., 0., 1.];
        }
    }
    fn vanilla_block_entity_submit(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut VanillaBlockEntitySubmitEvent<'_>,
    ) -> mod_api::Flow {
        let mut wish = self.0.lock().unwrap();
        wish.blocks.push((event.pos, event.block.to_owned()));
        if wish.block_quad {
            // A quad two blocks above the block's corner.
            let corners = [
                [0.0, 3.0, 0.0],
                [0.0, 2.0, 0.0],
                [1.0, 2.0, 0.0],
                [1.0, 3.0, 0.0],
            ];
            event
                .draw
                .quad("block/stone", corners, [0.0, 0.0, 16.0, 16.0], 0xFF_FFFF);
        }
        event.cancelled = wish.block_cancel;
        mod_api::Flow::Continue
    }
    fn replace_layer_definitions(
        &self,
        _: &mod_api::RegistrationContext,
        event: &mut ReplaceLayerDefinitionsEvent<'_>,
    ) {
        use mod_api::{CubeListBuilder, LayerDefinition, MeshDefinition, PartPose};
        if !self.0.lock().unwrap().replace_zombie {
            return;
        }
        // One 8-texel cube, its six faces, in place of the zombie's body.
        let mut mesh = MeshDefinition::new();
        let root = mesh.root();
        mesh.add_or_replace_child(
            root,
            "head",
            CubeListBuilder::create().add_box([-4.0, -8.0, -4.0], [8.0; 3]),
            PartPose::offset(0.0, 0.0, 0.0),
        );
        event.layers.push((
            "minecraft:zombie#main".into(),
            LayerDefinition::create(mesh, 64, 64),
        ));
        // Not a vanilla layer's id: left out.
        event.layers.push((
            "mymod:zombie#main".into(),
            LayerDefinition::create(MeshDefinition::new(), 64, 64),
        ));
    }
}

/// Whether two vertex runs are the very same, byte for byte.
fn same(a: &[Vertex], b: &[Vertex]) -> bool {
    bytemuck::cast_slice::<Vertex, u8>(a) == bytemuck::cast_slice::<Vertex, u8>(b)
}

/// The camera, south of the entity and looking at it.
const CAMERA: glam::DVec3 = glam::DVec3::new(0.5, 64.0, -4.5);

fn with_models(wish: &Arc<Mutex<Wish>>, check: impl FnOnce(&mut Game<'_>)) {
    let mods = vec![mod_api::ModEntry::new(
        "models",
        Box::new(Models(wish.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| {
            game.mobs.clear();
            check(game);
        });
    });
}

/// One frame of the level's mobs with only a mob of `kind`, id `id`.
fn frame(game: &mut Game<'_>, kind: &str, id: u32) -> Vec<Vertex> {
    let kind = game.res.mob_types().get(kind).unwrap().clone();
    let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
    game.mobs.clear();
    game.mobs.push(Mob::new(id, kind, at, 0.0));
    game.prepare_entity_culling(glam::DVec3::ZERO);
    let mut out = Vec::new();
    game.mob_geometry(CAMERA, 1.0, &mut out);
    out
}

/// A spider's body and its eyes (`SpiderEyesLayer`, `RenderTypes.eyes`): the mod sees both, and
/// what it changes of each changes only that draw.
#[test]
#[ignore = "daily"]
fn a_mod_retextures_restyles_and_cancels_a_spiders_model_draws() {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    with_models(&wish, |game| {
        let vanilla = frame(game, "minecraft:spider", 41);
        {
            let wish = wish.lock().unwrap();
            let (entity, kind, seen) = &wish.asked[0];
            assert_eq!((*entity, kind.as_str()), (41, "minecraft:spider"));
            assert_eq!(
                *seen,
                [
                    (
                        "minecraft:spider#main".to_owned(),
                        "entity/spider/spider".to_owned(),
                        ModelRenderType::Cutout
                    ),
                    (
                        "minecraft:spider#main".to_owned(),
                        "entity/spider/spider_eyes".to_owned(),
                        ModelRenderType::Eyes
                    ),
                ]
            );
        }
        // Unanswered: the very same vertices.
        assert!(same(&frame(game, "minecraft:spider", 41), &vanilla));
        // The eyes canceled: the body alone, which is half of what drew.
        wish.lock().unwrap().models = vec![(1, None, None, None, None, true)];
        let body = frame(game, "minecraft:spider", 41);
        assert_eq!(body.len() * 2, vanilla.len());
        assert!(same(&body, &vanilla[..body.len()]));
        // The body canceled: the eyes alone.
        wish.lock().unwrap().models = vec![(0, None, None, None, None, true)];
        assert!(same(
            &frame(game, "minecraft:spider", 41),
            &vanilla[body.len()..]
        ));
        // The body on the zombie's sprite: the same faces, other texture coordinates.
        let zombie = Some("entity/zombie/zombie");
        wish.lock().unwrap().models = vec![(0, zombie, None, None, None, false)];
        let retextured = frame(game, "minecraft:spider", 41);
        assert_eq!(retextured.len(), vanilla.len());
        assert!(
            retextured[..body.len()]
                .iter()
                .zip(&vanilla)
                .all(|(a, b)| a.pos == b.pos)
        );
        assert!(
            retextured[..body.len()]
                .iter()
                .zip(&vanilla)
                .any(|(a, b)| a.uv != b.uv)
        );
        assert!(same(&retextured[body.len()..], &vanilla[body.len()..]));
        // The body faded to half alpha and blended, with an emissive pass of the eyes' sprite.
        let eyes = Some("entity/spider/spider_eyes");
        let translucent = Some(ModelRenderType::Translucent);
        wish.lock().unwrap().models = vec![(0, None, Some(0x80FF_FFFF), translucent, eyes, false)];
        let faded = frame(game, "minecraft:spider", 41);
        assert_eq!(faded.len(), vanilla.len() + body.len(), "the extra pass");
        let alpha = |v: &Vertex| v.color >> 24;
        assert!(faded[..body.len()].iter().all(|v| alpha(v) == 0x80));
        assert!(
            faded[..body.len()]
                .iter()
                .all(|v| v.layer & horizon_client::gfx::OIT_ENTITY != 0)
        );
        assert!(vanilla[..body.len()].iter().all(|v| alpha(v) == 0xFF));
        // The emissive pass: the body's faces on the eyes' sprite, as the eyes draw it.
        let glow = &faded[body.len()..2 * body.len()];
        assert!(glow.iter().zip(&vanilla).all(|(a, b)| a.pos == b.pos));
        assert!(
            glow.iter()
                .zip(&vanilla[body.len()..])
                .all(|(a, b)| a.uv == b.uv)
        );
    });
}

/// `replace_layer_definitions` at start: the zombie's model becomes the mod's single cube, drawn
/// as the zombie, and a skeleton keeps vanilla's. In a child process running only this test: the
/// replaced layers are kept once per process.
#[test]
#[ignore = "daily"]
fn a_replaced_vanilla_layer_is_the_mobs_model() {
    const CHILD: &str = "HORIZON_REPLACED_LAYER_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let test = "game::native_model_hooks_tests::a_replaced_vanilla_layer_is_the_mobs_model";
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--include-ignored", "--nocapture"])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success());
        return;
    }
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let vanilla = horizon_client::mobs::EntityModelDocument::load(&root).unwrap();
    wish.lock().unwrap().replace_zombie = true;
    let mods = vec![mod_api::ModEntry::new(
        "models",
        Box::new(Models(wish.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::mods::register_layer_definitions(
            crate::game::execution_role::ExecutionRole::Client,
            &root,
        );
        let replaced = horizon_client::mobs::EntityModelDocument::load(&root).unwrap();
        for key in ["minecraft:skeleton#main", "minecraft:zombie_baby#main"] {
            assert_eq!(replaced.value()[key], vanilla.value()[key], "{key}");
        }
        assert_ne!(
            replaced.value()["minecraft:zombie#main"],
            vanilla.value()["minecraft:zombie#main"]
        );
        super::native_entity_refs::tests::with_client_game(|game| {
            let zombie = frame(game, "minecraft:zombie", 51);
            assert_eq!(zombie.len(), 6 * 4, "the cube's six faces, no other part");
            let skeleton = frame(game, "minecraft:skeleton", 52);
            assert!(skeleton.len() > 6 * 4, "{}", skeleton.len());
        });
    });
}

/// A vanilla skull and decorated pot as their renderers draw them, then the mods'
/// `vanilla_block_entity_submit` as the frame's block-entity pass asks it.
fn block_entities(game: &Game<'_>, blocks: &[([i32; 3], u32)]) -> Vec<Vertex> {
    use horizon_client::block_entity_render::{CacheOptions, Scene};
    let world = horizon_client::world::World::new(horizon_world::registry::BlockStateId(0), 1);
    let anim = |_: [i32; 3], _| Default::default();
    let camera = glam::DVec3::new(0.5, 64.5, -3.5);
    let scene = Scene {
        camera,
        spyglass_outline: false,
        orientation: glam::Quat::IDENTITY,
        anim: &anim,
        texts: None,
        partial: 1.0,
        game_time: 0,
        max_y: 320,
        world: &world,
        sprites: &game.gui.atlas.sprites,
        emissive: &game.gui.atlas.emissive,
        translucent_sprites: &game.gui.atlas.translucent,
        atlas_revision: game.gui.atlas.revision,
        nether: false,
        lid: &|_| 0.0,
        sign: &|_| None,
        sign_revision: None,
        banner: &|_, _| {},
        skull: &|_| None,
        glyph: &|_| Default::default(),
        glyphs: 0,
        font: None,
        dynamic_visible: None,
    };
    let mut out = Vec::new();
    game.res
        .block_entity_render()
        .render_with_cache_options_and_callbacks(
            &scene,
            blocks.iter(),
            CacheOptions::default(),
            0,
            None,
            &mut out,
            |_, _, _| {},
            |pos, state, start, out| {
                game.mod_vanilla_block_entity(pos, state, start, camera, 1.0, out)
            },
        );
    out
}

/// A mod adds a quad over a vanilla skull and a decorated pot, then cancels their own geometry;
/// unanswered, the block entities draw as their renderers draw them.
#[test]
#[ignore = "daily"]
fn a_mod_draws_over_and_in_place_of_vanilla_block_entities() {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    with_models(&wish, |game| {
        let registry = &game.pack.assets.registry;
        let skull = registry
            .default_state("minecraft:skeleton_skull")
            .unwrap()
            .0;
        let pot = registry.default_state("minecraft:decorated_pot").unwrap().0;
        let blocks = [([0, 64, 0], skull), ([2, 64, 0], pot)];
        let skull_alone = block_entities(game, &blocks[..1]);
        let pot_alone = block_entities(game, &blocks[1..]);
        assert!(!skull_alone.is_empty() && !pot_alone.is_empty());
        wish.lock().unwrap().blocks.clear();
        let vanilla = block_entities(game, &blocks);
        assert_eq!(vanilla.len(), skull_alone.len() + pot_alone.len());
        assert_eq!(
            wish.lock().unwrap().blocks,
            [
                ([0, 64, 0], "minecraft:skeleton_skull".to_owned()),
                ([2, 64, 0], "minecraft:decorated_pot".to_owned())
            ]
        );
        // Over each: its own geometry, then the quad two blocks above its corner.
        wish.lock().unwrap().block_quad = true;
        let over = block_entities(game, &blocks);
        assert_eq!(over.len(), vanilla.len() + 8);
        assert!(same(
            &over[..skull_alone.len()],
            &vanilla[..skull_alone.len()]
        ));
        let quad = &over[skull_alone.len()..skull_alone.len() + 4];
        // Camera-relative: the skull's corner is at x 0, y 64 and the camera at y 64.5.
        let low = quad.iter().map(|v| v.pos[1]).fold(f32::MAX, f32::min);
        assert!((low - 1.5).abs() < 1e-4, "{low}");
        // Canceled: the quads alone.
        wish.lock().unwrap().block_cancel = true;
        assert_eq!(block_entities(game, &blocks).len(), 8);
    });
}

/// `block_entity_pose` moves the geometry of the block entity it answers for, in blocks from the
/// block's corner, and leaves the others where they were.
#[test]
#[ignore = "daily"]
fn a_mod_poses_the_block_entity_at_a_position() {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    wish.lock().unwrap().lift = true;
    with_models(&wish, |game| {
        let chest = game
            .pack
            .assets
            .registry
            .default_state("minecraft:chest")
            .unwrap()
            .0;
        let camera = glam::DVec3::new(5.0, 60.0, 5.0);
        // A vertex at the block's (1, 0, 0) corner, camera-relative, its normal facing east.
        let vertex = |pos: [f32; 3]| Vertex {
            pos,
            normal: [127, 0, 0, 0],
            ..bytemuck::Zeroable::zeroed()
        };
        let mut out = vec![vertex([1.0, 4.0, 0.0])];
        game.pose_block_entity([5, 64, 5], chest, 0, camera, &mut out);
        assert_eq!(out[0].pos, [0.0, 5.0, 0.0]);
        assert_eq!(out[0].normal, [0, 0, -127, 0]);
        let mut other = vec![vertex([2.0, 4.0, 0.0])];
        game.pose_block_entity([6, 64, 5], chest, 0, camera, &mut other);
        assert_eq!(other[0].pos, [2.0, 4.0, 0.0]);
    });
}
