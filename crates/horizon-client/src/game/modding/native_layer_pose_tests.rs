//! What a mod draws over a living entity finds the model as vanilla's layers do (`to_model`), with
//! bent see-through faces (`smooth_quad`); a player's ears can be hidden, and a mannequin wears a
//! mod's cape.
use super::{Game, native_mob_draw::PlayerRender};
use horizon_client::{gfx::OIT_ENTITY, mesher::Vertex, mobs::Mob};
use mod_api::{
    ClientHost, Hooks, ModEntry, PlayerCapeTexturesEvent, RenderLivingPostEvent,
    RenderPlayerPreEvent,
};
use std::sync::{Arc, Mutex};

const CAMERA: glam::DVec3 = glam::DVec3::new(0.5, 64.0, -4.5);
/// From the camera to the entity's feet.
const FEET: [f32; 3] = [0.0, 0.0, 5.0];
const CAPE: &str = "entity/equipment/wings/elytra";

/// The points a post hook draws a face through, in the model's space, and the names it heard.
#[derive(Default)]
struct State {
    corners: [[f32; 3]; 4],
    normals: [[f32; 3]; 4],
    capes: Vec<String>,
    hide: Option<&'static str>,
}
struct Layer(Arc<Mutex<State>>);

#[mod_api::__subscriptions]
impl Hooks for Layer {
    fn render_living_post(&self, _: &dyn ClientHost, event: &mut RenderLivingPostEvent<'_>) {
        let state = self.0.lock().unwrap();
        let draw = &mut *event.draw;
        draw.push();
        assert!(draw.to_model());
        let uv = [[0.0, 0.0], [0.0, 16.0], [16.0, 16.0], [16.0, 0.0]];
        let colors = [0x8000_00FF, 0xFFFF_FFFF, 0xFFFF_FFFF, 0xFFFF_FFFF];
        assert!(draw.smooth_quad("block/stone", state.corners, state.normals, uv, colors));
        assert!(!draw.smooth_quad("block/none", state.corners, state.normals, uv, colors));
        let nan = [[f32::NAN; 3]; 4];
        assert!(!draw.smooth_quad("block/stone", state.corners, nan, uv, colors));
        draw.pop();
    }
    fn render_player_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut RenderPlayerPreEvent<'_>,
    ) -> mod_api::Flow {
        if let Some(part) = self.0.lock().unwrap().hide {
            event.hidden.hide_named(part).unwrap();
        }
        mod_api::Flow::Continue
    }
    fn player_cape_textures(&self, _: &dyn ClientHost, event: &mut PlayerCapeTexturesEvent<'_>) {
        if event.who.local {
            return;
        }
        let name = event.who.name.to_owned();
        self.0.lock().unwrap().capes.push(name);
        *event.cape = Some(CAPE.into());
    }
}

fn with_layer(check: impl FnOnce(&mut Game<'_>, &Mutex<State>)) {
    let state: Arc<Mutex<State>> = Arc::default();
    let mods = vec![ModEntry::new("layer", Box::new(Layer(state.clone())))];
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_entity_refs::tests::with_client_game(|game| {
            game.prepare_entity_culling(glam::DVec3::ZERO);
            check(game, &state);
        });
    });
}
fn mob(game: &Game<'_>, kind: &str) -> Mob {
    let kind = game.res.mob_types().get(kind).unwrap().clone();
    let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
    Mob::new(90, kind, at, 0.0)
}
fn post(game: &Game<'_>, mob: &Mob) -> Vec<Vertex> {
    let mut out = Vec::new();
    game.mod_render_post(mob, None, None, 1.0, CAMERA, 0xF0, &mut out);
    out
}

/// `LivingEntityRenderer.submit`: turned by `180 - bodyRot`, then `scale(-1, -1, 1)` and
/// `translate(0, -1.501, 0)`. A zombie looking south has its model's root 1.501 above its feet, +x to
/// the east, +y down and -z ahead; dead, `setupRotations` has turned it by 90 degrees, head to the east.
#[test]
#[ignore = "daily"]
fn a_mods_layer_starts_at_the_model_as_vanillas_do() {
    with_layer(|game, state| {
        state.lock().unwrap().corners =
            [[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
        // Two up, two ahead, in the model's space.
        state.lock().unwrap().normals = [
            [0.0, -2.0, 0.0],
            [0.0, -2.0, 0.0],
            [0.0, 0.0, -1.0],
            [0.0, 0.0, -1.0],
        ];
        let mut zombie = mob(game, "minecraft:zombie");
        let close = |out: &[Vertex], from_feet: [[f32; 3]; 4]| {
            assert_eq!(out.len(), 8);
            // The back is the same corners the other way round; each side culls the other.
            for (front, back) in out.iter().zip(out.iter().rev()) {
                assert_eq!((front.pos, front.uv), (back.pos, back.uv));
                assert_eq!(front.normal, [0, 0, 0, 1]);
            }
            for (v, want) in out.iter().zip(from_feet) {
                for axis in 0..3 {
                    let off = v.pos[axis] - FEET[axis] - want[axis];
                    assert!(off.abs() < 1e-4, "{:?} {want:?}", v.pos);
                }
            }
        };
        let out = post(game, &zombie);
        close(
            &out,
            [
                [0.0, 1.501, 0.0],
                [1.0, 1.501, 0.0],
                [0.0, 0.501, 0.0],
                [0.0, 1.501, 1.0],
            ],
        );
        // The first corner is blue at half its opacity; the lit white ones differ by their normals.
        assert_eq!(out[0].color >> 24, 0x80);
        assert_eq!(out[0].color & 0xFFFF, 0, "no red nor green");
        assert_eq!(out[1].color >> 24, 0xFF);
        assert_ne!(out[1].color, out[2].color, "up and ahead are lit apart");
        assert_eq!(out[2].color, out[3].color);
        // `PER_FACE_LIGHTING`: seen from behind, up is lit as down is: 0.4 of full light.
        assert_eq!(out[6].color.to_le_bytes(), [102, 102, 102, 255]);
        assert!(out.iter().all(|v| v.layer & OIT_ENTITY != 0));
        // deathTime 20: sqrt((20 + 1 - 1) / 20 * 1.6), at most 1, times getFlipDegrees' 90.
        zombie.death_time = 20;
        let root = [1.501, 0.0, 0.0];
        close(
            &post(game, &zombie),
            [
                root,
                [1.501, -1.0, 0.0],
                [0.501, 0.0, 0.0],
                [1.501, 0.0, 1.0],
            ],
        );
    });
}

/// A layer added to the renderer (`register_entity_layers`) finds the model where a post hook does.
#[test]
#[ignore = "daily"]
fn an_added_layer_starts_at_the_model_too() {
    use mod_api::{
        BlockEntityDrawContext, EntityRenderLayer, EntityRenderState, LayerTarget, PosedParts,
    };
    struct Root;
    impl EntityRenderLayer for Root {
        fn submit(
            &self,
            _: &EntityRenderState,
            _: Option<&PosedParts>,
            draw: &mut dyn BlockEntityDrawContext,
        ) -> Result<(), String> {
            assert!(draw.to_model());
            draw.quad("block/stone", CORNERS, [0.0, 0.0, 16.0, 16.0], 0xFF_FFFF);
            Ok(())
        }
    }
    struct Adds;
    #[mod_api::__subscriptions]
    impl Hooks for Adds {
        fn register_entity_layers(
            &self,
            _: &mod_api::RegistrationContext,
            event: &mut mod_api::RegisterEntityLayersEvent<'_>,
        ) {
            let zombie = LayerTarget::Entity("minecraft:zombie".into());
            event.layers.add(zombie, Arc::new(Root)).unwrap();
        }
    }
    const CORNERS: [[f32; 3]; 4] = [[0.0; 3], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0], [1.0, 0.0, 0.0]];
    let mods = vec![ModEntry::new("adds", Box::new(Adds))];
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_entity_refs::tests::with_client_game(|game| {
            game.resolve_entity_renderers();
            let mut zombie = mob(game, "minecraft:zombie");
            for death_time in [0, 20] {
                zombie.death_time = death_time;
                let (mut out, layers) = (Vec::new(), game.mod_layers(&zombie));
                game.mod_layer_geometry(&zombie, None, None, layers, 1.0, CAMERA, 0xF0, &mut out);
                let model = horizon_client::mobs::render::base_transform(&zombie, 1.0, CAMERA);
                assert_eq!(out.len(), 4);
                for (v, corner) in out.iter().zip(CORNERS) {
                    let want = model.transform_point3(corner.into());
                    assert!(
                        (want - glam::Vec3::from(v.pos)).length() < 1e-4,
                        "{:?} {want}",
                        v.pos
                    );
                }
            }
        });
    });
}

/// `Deadmau5EarsLayer`: two boxes of six faces. `render_player_pre` hides them by the name `ears`,
/// and with them nothing else of the player.
#[test]
#[ignore = "daily"]
fn a_mod_hides_the_named_players_own_ears() {
    with_layer(|game, state| {
        let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
        game.mobs.clear();
        game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, at).unwrap());
        game.camera_type = horizon_client::camera::CameraType::ThirdPersonBack;
        game.tick_player_model();
        let quads = |game: &mut Game<'_>, name: &str, hide| {
            state.lock().unwrap().hide = hide;
            match game.remote.as_mut() {
                Some(remote) => remote.profile_name = name.into(),
                None => game.lan_acting_name = Some(name.into()),
            }
            let mut out = Vec::new();
            game.player_model_geometry(CAMERA, 1.0, None, &mut out);
            out.len() / 4
        };
        let plain = quads(game, "Other", None);
        assert_eq!(quads(game, "Other", Some("ears")), plain);
        assert_eq!(quads(game, "deadmau5", None), plain + 12);
        assert_eq!(quads(game, "deadmau5", Some("ears")), plain);
    });
}

/// `AvatarRenderer` draws a mannequin as a player: its cape is asked for with its profile's name.
#[test]
#[ignore = "daily"]
fn a_mannequin_wears_a_mods_cape() {
    with_layer(|game, state| {
        let mut mannequin = mob(game, "minecraft:mannequin");
        let zombie = mob(game, "minecraft:zombie");
        assert_eq!(
            game.cape_look(&mannequin, None, 1.0).cape.as_deref(),
            Some(CAPE)
        );
        let profile = mannequin.profile.get_or_insert_default();
        profile.name = Some("Statue".into());
        let mut out = Vec::new();
        game.avatar_layers_geometry(&mannequin, None, true, CAMERA, 1.0, 0, &mut out);
        assert_eq!(out.len(), 24, "PlayerCapeModel's one box");
        let heard = state.lock().unwrap().capes.clone();
        assert_eq!(heard, ["", "Statue"]);
        assert_eq!(game.cape_look(&zombie, None, 1.0).cape, None);
        // A player keeps its own name.
        let who = PlayerRender {
            name: "Other",
            local: false,
        };
        game.cape_look(&mannequin, Some(who), 1.0);
        assert_eq!(state.lock().unwrap().capes.last().unwrap(), "Other");
    });
}
