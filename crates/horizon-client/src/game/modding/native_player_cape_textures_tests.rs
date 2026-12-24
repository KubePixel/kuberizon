//! `player_cape_textures`: a mod gives a player another cape and other wings.
use super::{Game, native_mob_draw::PlayerRender};
use horizon_client_render::render_geometry::Vertex;
use mod_api::{Hooks, PlayerCapeTexturesEvent};
use std::sync::{Arc, Mutex};

/// What the mod heard (the player, its cape, elytra and `show_cape`), and what it answers.
#[derive(Default)]
struct State {
    heard: Vec<(String, bool, Option<String>, Option<String>, bool)>,
    cape: Option<String>,
    elytra: Option<String>,
    show_cape: bool,
}

struct Cloak(Arc<Mutex<State>>);

#[mod_api::__subscriptions]
impl Hooks for Cloak {
    fn player_cape_textures(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut PlayerCapeTexturesEvent<'_>,
    ) {
        let mut state = self.0.lock().unwrap();
        state.heard.push((
            event.who.name.to_owned(),
            event.who.local,
            event.cape.clone(),
            event.elytra.clone(),
            event.show_cape,
        ));
        *event.cape = state.cape.clone();
        *event.elytra = state.elytra.clone();
        event.show_cape = state.show_cape;
    }
}

const CAPE: &str = "cloak:cape";
const WINGS: &str = "cloak:wings";

/// This window's player, standing at the camera's feet with its back to it.
fn player(game: &mut Game<'_>) {
    let at = horizon_core::geometry::Vec3::new(0.0, 64.0, 0.0);
    game.mobs.clear();
    game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, at).unwrap());
    game.camera_type = horizon_client::camera::CameraType::ThirdPersonBack;
    game.tick_player_model();
    game.prepare_entity_culling(glam::DVec3::ZERO);
}

/// The vertices of the player's own draw that sample `sprite`.
fn drawn(game: &Game<'_>, sprite: &str) -> Vec<Vertex> {
    let mut out = Vec::new();
    game.player_model_geometry(glam::DVec3::new(0.0, 65.0, 0.0), 1.0, None, &mut out);
    let r = game.gui.atlas.sprites[sprite];
    let inside = |v: &Vertex| {
        (r.u0 - 1e-6..=r.u1 + 1e-6).contains(&v.uv[0])
            && (r.v0 - 1e-6..=r.v1 + 1e-6).contains(&v.uv[1])
    };
    out.retain(inside);
    out
}

#[test]
#[ignore = "daily"]
fn a_mod_gives_a_player_a_cape_and_wings() {
    let state: Arc<Mutex<State>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "cloak",
        Box::new(Cloak(state.clone())),
    )];
    mod_platform::testing::with_mods(mods.into(), || {
        super::native_entity_refs::tests::with_client_game(|game| {
            // A green cape twice vanilla's size, see-through below its middle, and red wings.
            let green = |at: usize| [0, 255, 0, if at / 128 < 34 { 255 } else { 128 }];
            for (name, size, pixels) in [
                (CAPE, [128, 64], (0..128 * 64).flat_map(green).collect()),
                (WINGS, [64, 32], [255, 0, 0, 255].repeat(64 * 32)),
            ] {
                let id = mod_api::Identifier::parse(name).unwrap();
                let pixels: Vec<u8> = pixels;
                let atlas = &mut game.gui.atlas;
                game.dynamic_textures
                    .create(atlas, Some("cloak"), &id, size, &pixels)
                    .unwrap();
            }
            player(game);
            let set = |cape: Option<&str>, elytra: Option<&str>, show_cape| {
                *state.lock().unwrap() = State {
                    heard: Vec::new(),
                    cape: cape.map(str::to_owned),
                    elytra: elytra.map(str::to_owned),
                    show_cape,
                };
            };
            // The player has no cape of its own; the mod puts one on it.
            set(Some(CAPE), None, true);
            let cape = drawn(game, CAPE);
            let name = game.own_profile_name();
            assert_eq!(
                state.lock().unwrap().heard,
                [(name, true, None, None, true)],
                "asked once"
            );
            // PlayerCapeModel's one box, 10x16x1: six faces, over texels 0 to 22 of 64 across
            // and 0 to 17 of 32 down.
            assert_eq!(cape.len(), 24);
            let r = game.gui.atlas.sprites[CAPE];
            let most = |at: usize, from: f32, to: f32| {
                let far = cape.iter().map(|v| v.uv[at]).fold(f32::MIN, f32::max);
                (far - from) / (to - from)
            };
            assert!((most(0, r.u0, r.u1) - 22.0 / 64.0).abs() < 1e-4);
            assert!((most(1, r.v0, r.v1) - 17.0 / 32.0).abs() < 1e-4);
            // See-through pixels blend in improved transparency too.
            let oit = horizon_client::gfx::OIT_ENTITY;
            assert!(cape.iter().all(|v| v.layer & oit != 0));
            // `showCape` off, a name the atlas lacks.
            set(Some(CAPE), None, false);
            assert!(drawn(game, CAPE).is_empty());
            set(Some("cloak:none"), None, true);
            assert!(drawn(game, CAPE).is_empty());
            // WingsLayer.getPlayerElytraTexture: the skin's elytra, else its shown cape, else
            // the equipment's own; and CapeLayer draws nothing under wings.
            let elytra = horizon_client::items::ItemStack::new("minecraft:elytra", 1);
            game.armor[1] = Some(elytra);
            game.tick_player_model();
            let own = "entity/equipment/wings/elytra";
            for (cape, wings, show, from) in [
                (Some(CAPE), Some(WINGS), true, WINGS),
                (Some(CAPE), None, true, CAPE),
                (Some(CAPE), None, false, own),
                (None, Some(WINGS), false, WINGS),
            ] {
                set(cape, wings, show);
                for sprite in [CAPE, WINGS, own] {
                    let count = drawn(game, sprite).len();
                    // ElytraModel: two wings, a box each.
                    assert_eq!(count, if sprite == from { 48 } else { 0 }, "{sprite}");
                }
            }
        });
    });
}

/// `AvatarRenderer.extractRenderState`: `showCape` is `isModelPartShown(CAPE)`, another player's
/// Skin Customization, which hides its cape and gives its wings the elytra's own texture.
#[test]
#[ignore = "daily"]
fn another_players_hidden_cape_is_not_drawn() {
    super::native_entity_refs::tests::with_client_game(|game| {
        player(game);
        let kind = game.res.player_type().clone().unwrap();
        let at = horizon_core::geometry::Vec3::new(0.0, 64.0, 0.0);
        let mut other = horizon_client::mobs::Mob::new(66, kind, at, 0.0);
        other.cape = Some("entity/equipment/wings/elytra".into());
        let who = PlayerRender {
            name: "Other",
            local: false,
        };
        let mut count = |hidden: u8| {
            other.extra.hidden_model_parts = hidden;
            let mut out = Vec::new();
            let camera = glam::DVec3::ZERO;
            game.avatar_layers_geometry(&other, Some(who), true, camera, 1.0, 0, &mut out);
            let look = game.cape_look(&other, Some(who), 1.0);
            (out.len(), look.wings().is_some())
        };
        assert_eq!(count(0), (24, true));
        assert_eq!(count(1), (0, false));
        // The jacket's bit is another part's.
        assert_eq!(count(2), (24, true));
    });
}
