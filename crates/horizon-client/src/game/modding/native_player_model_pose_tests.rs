//! `player_model_pose`: a mod writes a player's model parts after vanilla's animation
//! (`PlayerModel.setupAnim`'s return), and the body draws them.
use super::Game;
use mod_api::{Hooks, HumanoidPart, PlayerModelPoseEvent, RenderPlayerPostEvent};
use std::sync::{Arc, Mutex};

/// What the mod saw: the vanilla parts in `player_model_pose`, the drawn ones in
/// `render_player_post`.
#[derive(Default)]
struct Seen {
    vanilla: Option<mod_api::PosedParts>,
    local: Option<bool>,
    drawn: Option<mod_api::PosedParts>,
}

/// Raises the right arm forward and hides the left leg.
struct Raise(Arc<Mutex<Seen>>);

#[mod_api::__subscriptions]
impl Hooks for Raise {
    fn player_model_pose(&self, _: &dyn mod_api::ClientHost, event: &mut PlayerModelPoseEvent<'_>) {
        let mut seen = self.0.lock().unwrap();
        seen.vanilla = Some(*event.parts);
        seen.local = Some(event.who.local);
        let arm = event.parts.get_mut(HumanoidPart::RightArm).unwrap();
        arm.pose.x_rot = -std::f32::consts::FRAC_PI_2;
        arm.pose.y_scale = 1.5;
        event.parts.get_mut(HumanoidPart::LeftLeg).unwrap().visible = false;
    }
    fn render_player_post(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut RenderPlayerPostEvent<'_>,
    ) {
        self.0.lock().unwrap().drawn = event.parts.copied();
    }
}

/// This window's player in third person, drawn by the game's own path for it.
fn own_player_frame(game: &mut Game<'_>) {
    let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
    let mut player = horizon_client::motion::PlayerMotion::new(game.motion, at).unwrap();
    player.entity_id = 4321;
    game.player = Some(player);
    if let Some(remote) = game.remote.as_mut() {
        remote.entity_id = 4321;
    }
    game.camera_type = horizon_client::camera::CameraType::ThirdPersonBack;
    game.tick_player_model();
    game.prepare_entity_culling(glam::DVec3::ZERO);
    let mut out = Vec::new();
    game.player_model_geometry(glam::DVec3::new(0.5, 64.0, -4.5), 1.0, None, &mut out);
}

#[test]
#[ignore = "daily"]
fn a_mod_poses_the_players_model_after_vanillas_animation() {
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "raise",
        Box::new(Raise(seen.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| {
            game.mobs.clear();
            own_player_frame(game);
        });
    });
    let seen = seen.lock().unwrap();
    assert_eq!(seen.local, Some(true));
    // PlayerModel.createMesh: the right arm hangs at (-5, 2, 0), the left leg stands at
    // (1.9, 12, 0); standing still, neither is turned.
    let vanilla = seen.vanilla.expect("the hook was asked");
    let arm = vanilla.get(HumanoidPart::RightArm).unwrap().pose;
    assert_eq!((arm.x, arm.y, arm.z), (-5.0, 2.0, 0.0));
    let leg = vanilla.get(HumanoidPart::LeftLeg).unwrap();
    assert_eq!(
        (leg.pose.x, leg.pose.y, leg.pose.z, leg.visible),
        (1.9, 12.0, 0.0, true)
    );
    // The body drew what the mod wrote.
    let drawn = seen.drawn.expect("the post hook got the drawn parts");
    let arm = drawn.get(HumanoidPart::RightArm).unwrap().pose;
    assert_eq!(
        (arm.x, arm.x_rot, arm.y_scale),
        (-5.0, -std::f32::consts::FRAC_PI_2, 1.5)
    );
    assert!(!drawn.get(HumanoidPart::LeftLeg).unwrap().visible);
    assert!(drawn.get(HumanoidPart::RightLeg).unwrap().visible);
}
