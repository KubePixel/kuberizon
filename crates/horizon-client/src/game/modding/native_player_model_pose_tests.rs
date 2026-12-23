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
        // Not Enough Animations' rotation lock: the body turns a quarter, the head stays.
        event.body_yaw += 90.0;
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
    // The body turned 90 degrees, so the head, relative to it, turned back as far.
    let head = |parts: mod_api::PosedParts| parts.get(HumanoidPart::Head).unwrap().pose.y_rot;
    let back = head(vanilla) - head(drawn);
    assert!((back - std::f32::consts::FRAC_PI_2).abs() < 1e-6, "{back}");
}

/// Opts this window's body into first person with only its arms (Player Animation Library's
/// `THIRD_PERSON_MODEL` mode with `FirstPersonConfiguration`'s arms shown).
struct ArmsInFirstPerson;

#[mod_api::__subscriptions]
impl Hooks for ArmsInFirstPerson {
    fn render_first_person_body(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::RenderFirstPersonBodyEvent<'_>,
    ) {
        event.body.show = true;
        for part in [
            HumanoidPart::Head,
            HumanoidPart::Body,
            HumanoidPart::RightLeg,
            HumanoidPart::LeftLeg,
        ] {
            event.body.hidden.hide(part);
        }
    }
}

/// In first person, a mod that opted the body in poses its arms as in third person: the
/// first-person body is the same model, asked `player_model_pose` and drawn with its answer.
#[test]
#[ignore = "daily"]
fn a_mod_poses_the_first_person_body_it_opted_in() {
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let mods = vec![
        mod_api::ModEntry::new("arms", Box::new(ArmsInFirstPerson)),
        mod_api::ModEntry::new("raise", Box::new(Raise(seen.clone()))),
    ]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| {
            game.mobs.clear();
            own_player_frame(game);
            *seen.lock().unwrap() = Seen::default();
            game.camera_type = horizon_client::camera::CameraType::FirstPerson;
            let body = game.first_person_body(1.0);
            assert!(body.is_some(), "the mod opted the body in");
            let mut out = Vec::new();
            let camera = glam::DVec3::new(0.5, 64.0, -4.5);
            game.player_model_geometry(camera, 1.0, body.as_ref(), &mut out);
            assert!(!out.is_empty(), "the arms drew");
        });
    });
    let seen = seen.lock().unwrap();
    assert_eq!(seen.local, Some(true));
    let drawn = seen.drawn.expect("the post hook got the drawn parts");
    let arm = drawn.get(HumanoidPart::RightArm).unwrap();
    assert_eq!(
        (arm.pose.x_rot, arm.visible),
        (-std::f32::consts::FRAC_PI_2, true)
    );
    assert!(!drawn.get(HumanoidPart::Head).unwrap().visible);
}

/// Draws every player in one pose.
struct DrawnAs(
    mod_api::Pose,
    Arc<Mutex<Seen>>,
    Arc<Mutex<Vec<mod_api::Pose>>>,
);

#[mod_api::__subscriptions]
impl Hooks for DrawnAs {
    fn render_player_pre(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::RenderPlayerPreEvent<'_>,
    ) -> mod_api::Flow {
        self.2.lock().unwrap().push(*event.pose);
        *event.pose = self.0;
        mod_api::Flow::Continue
    }
    fn player_model_pose(&self, _: &dyn mod_api::ClientHost, event: &mut PlayerModelPoseEvent<'_>) {
        self.1.lock().unwrap().vanilla = Some(*event.parts);
    }
}

/// `HumanoidModel.setupAnim`: `isCrouching` leans the body 0.5 forward and moves it to y 3.2 and
/// the legs to z 4; `render_player_pre` decides it before the model is animated.
#[test]
#[ignore = "daily"]
fn a_mod_draws_a_sneaking_player_upright_and_a_standing_one_crouched() {
    use mod_api::Pose;
    let drawn_as = |to: Pose, sneaks: bool| {
        let (seen, was): (Arc<Mutex<Seen>>, Arc<Mutex<Vec<Pose>>>) = Default::default();
        let mods = vec![mod_api::ModEntry::new(
            "drawn_as",
            Box::new(DrawnAs(to, seen.clone(), was.clone())),
        )]
        .into();
        mod_platform::testing::with_mods(mods, || {
            super::native_entity_refs::tests::with_client_game(|game| {
                game.mobs.clear();
                own_player_frame(game);
                let model = game.player_model.as_mut().unwrap();
                model.extra.crouching = sneaks;
                model.extra.avatar_pose = match sneaks {
                    true => horizon_client::pose::Pose::Crouching,
                    false => horizon_client::pose::Pose::Standing,
                };
                was.lock().unwrap().clear();
                let mut out = Vec::new();
                let camera = glam::DVec3::new(0.5, 64.0, -4.5);
                game.player_model_geometry(camera, 1.0, None, &mut out);
                assert_eq!(
                    game.player_model.as_ref().unwrap().extra.crouching,
                    sneaks,
                    "only the drawing changes"
                );
            });
        });
        let parts = seen.lock().unwrap().vanilla.unwrap();
        let body = parts.get(HumanoidPart::Body).unwrap().pose;
        let leg = parts.get(HumanoidPart::RightLeg).unwrap().pose;
        let was = was.lock().unwrap().clone();
        (was, body.x_rot, body.y, leg.z)
    };
    let upright = (0.0, 0.0, 0.0);
    let crouched = (0.5, 3.2, 4.0);
    for (to, sneaks, came, (lean, y, leg)) in [
        (Pose::Standing, true, Pose::Crouching, upright),
        (Pose::Crouching, true, Pose::Crouching, crouched),
        (Pose::Crouching, false, Pose::Standing, crouched),
    ] {
        let seen = drawn_as(to, sneaks);
        assert_eq!(seen.0, [came]);
        assert_eq!((seen.1, seen.2, seen.3), (lean, y, leg), "{to:?} {sneaks}");
    }
}
