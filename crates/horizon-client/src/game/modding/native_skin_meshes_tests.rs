//! `set_skin_meshes`: a mod's faces on every model that wears a skin.
use super::Game;
use horizon_client::{items::ItemStack, mesher::Vertex, mobs::Mob};
use mod_api::{HumanoidPart, ModelPolygon, ModelVertex, SkinMeshes};

/// What a head without a profile wears.
const STEVE: &str = "entity/player/slim/steve";

/// One face over the whole skin at `z` in the part's frame.
fn face(z: f32) -> ModelPolygon {
    let corner = |x, y| ModelVertex::new([x * 8.0, y * 8.0, z], x, y);
    let corners = [
        corner(1.0, 0.0),
        corner(0.0, 0.0),
        corner(0.0, 1.0),
        corner(1.0, 1.0),
    ];
    ModelPolygon::new(corners, [0.0, 0.0, -1.0])
}

/// How many of `out`'s faces span the whole skin.
fn faces(game: &Game<'_>, skin: &str, out: &[Vertex]) -> usize {
    let r = game.gui.atlas.sprites[skin];
    let whole = |quad: &&[Vertex; 4]| {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-5;
        near(quad[0].uv[0], r.u1) && near(quad[1].uv[0], r.u0) && near(quad[2].uv[1], r.v1)
    };
    out.as_chunks::<4>().0.iter().filter(whole).count()
}

/// The hat of a player, a mannequin and the player in a screen, the sleeve of the first-person arm
/// and the hat of a worn head: the mod's face in place of a cube's six, and the cubes again after.
#[test]
#[ignore = "daily"]
fn a_mods_meshes_draw_on_all_that_wears_the_skin() {
    super::native_entity_refs::tests::with_client_game(|game| {
        // Skins are looked up for a session's players.
        let (client, _server) = horizon_protocol::connection::Pipe::pair();
        game.connect_local(client, "SkinMeshes").unwrap();
        let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
        let camera = glam::DVec3::new(0.5, 64.0, -4.5);
        game.mobs.clear();
        game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, at).unwrap());
        game.camera_type = horizon_client::camera::CameraType::ThirdPersonBack;
        game.tick_player_model();
        let mannequin = game.res.mob_types()["minecraft:mannequin"].clone();
        let mut mannequin = Mob::new(66, mannequin, at, 0.0);
        mannequin.profile = Some(Default::default());
        game.mobs.push(mannequin);
        let zombie = game.res.mob_types()["minecraft:zombie"].clone();
        let mut zombie = Mob::new(31, zombie, at, 0.0);
        let head = ItemStack::new("minecraft:player_head", 1);
        let slot = horizon_items::equipment::HEAD;
        zombie.extra.set_slot_stack(slot, Some(head));
        let draw = |game: &mut Game<'_>| {
            game.update_remote_skins();
            let model = game.player_model.as_ref().unwrap();
            let own = model
                .skin
                .clone()
                .unwrap_or_else(|| model.kind.texture.to_string());
            game.prepare_entity_culling(glam::DVec3::ZERO);
            let mut out: [Vec<Vertex>; 4] = Default::default();
            game.player_model_geometry(camera, 1.0, None, &mut out[0]);
            game.mob_geometry(camera, 1.0, &mut out[1]);
            game.first_person_arm(false, glam::Mat4::IDENTITY, 0xF0, 1.0, &mut out[2]);
            game.head_item_geometry(&zombie, camera, 1.0, 0xF0, true, &mut out[3]);
            let skins = [&own, &*game.mobs[0].kind.texture.to_string(), &own, STEVE];
            std::array::from_fn::<_, 4, _>(|i| (out[i].len() / 4, faces(game, skins[i], &out[i])))
        };
        let vanilla = draw(game);
        assert!(
            vanilla.iter().all(|(all, own)| *all > 6 && *own == 0),
            "{vanilla:?}"
        );
        let mut meshes = SkinMeshes::new(vec![
            (HumanoidPart::Hat, vec![face(-5.0)]),
            (HumanoidPart::RightSleeve, vec![face(-3.0), face(3.0)]),
        ]);
        meshes.skull_hat = Some(vec![face(-4.5); 3]);
        let own = game.player_model.as_ref().unwrap();
        let own = own
            .skin
            .clone()
            .unwrap_or_else(|| own.kind.texture.to_string());
        let texture = game.mobs[0].kind.texture.to_string();
        for skin in [&own, &texture, STEVE] {
            assert!(game.set_skin_meshes(skin, Some(meshes.clone())));
        }
        let given = draw(game);
        // The hat and one sleeve, a cube each, are three faces.
        let of = |i: usize, less: usize, own: usize| (vanilla[i].0 - less + own, own);
        assert_eq!(given[0], of(0, 12, 3), "the player");
        assert_eq!(given[1], of(1, 12, 3), "the mannequin");
        assert_eq!(given[2], of(2, 6, 2), "the first-person arm");
        assert_eq!(given[3], of(3, 6, 3), "a worn head");
        for skin in [&own, &texture, STEVE] {
            game.set_skin_meshes(skin, None);
        }
        assert_eq!(draw(game), vanilla);
        // Refusals.
        assert!(!game.set_skin_meshes(STEVE, None));
        let hat = |mesh| Some(SkinMeshes::new(vec![(HumanoidPart::Hat, mesh)]));
        assert!(!game.set_skin_meshes(STEVE, hat(vec![face(f32::NAN)])));
        let many = vec![face(0.0); mod_api::SKIN_MESH_POLYGONS + 1];
        assert!(!game.set_skin_meshes(STEVE, hat(many)));
    });
}
