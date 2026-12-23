#![cfg(test)]
//! `horizon:rider_poses`: a Horizon server's word on which riders are drawn standing.
use crate::game::{
    Audio, Game, Options, Progress, Settings, execution_role::ExecutionRole, load_resources,
};
use horizon_protocol::packets::{
    configuration::CustomPayload,
    play::{self, Clientbound as C},
};

type Changes = std::sync::Arc<std::sync::Mutex<Vec<(u32, Option<u32>, Option<u32>, [f64; 3])>>>;
struct Riding(Changes);
#[mod_api::__subscriptions]
impl mod_api::Hooks for Riding {
    fn client_riding_changed(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::ClientRidingChangedEvent,
    ) {
        let change = (event.rider, event.vehicle, event.was, event.position);
        self.0.lock().unwrap().push(change);
    }
}

/// A client that is told its zombie rider stands draws it standing, with no part of its own, and
/// sits it again when the set no longer names it.
#[test]
#[ignore = "daily"]
fn a_servers_rider_poses_stand_a_remote_rider() {
    let root = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let settings = Settings::default();
    let loaded = load_resources(
        horizon_assets::resource_source::ResourceRoot::directory(root.clone()),
        Vec::new(),
        None,
        &root,
        &settings,
        std::time::Instant::now(),
        false,
        ExecutionRole::IntegratedServer,
        &Progress::new(),
        &mut |_, _| unreachable!(),
    )
    .unwrap();
    let mut options = Options::parse(std::iter::empty()).unwrap().unwrap();
    options.resources = root.clone();
    options.execution_role = ExecutionRole::Client;
    let mut game = Game::new(
        &loaded.resources,
        loaded.pack,
        loaded.gui.unwrap(),
        options,
        settings,
        Audio::silent(&horizon_assets::resource_source::ResourceSource::directory(
            root.clone(),
        )),
        None,
    )
    .unwrap();
    let (client, _server) = horizon_protocol::connection::Pipe::pair();
    game.connect_local(client, "RiderPosesTest").unwrap();
    for (id, name) in [(41, "minecart"), (43, "zombie")] {
        let kind = game
            .remote
            .as_ref()
            .unwrap()
            .builtin
            .get("minecraft:entity_type")
            .unwrap()
            .id(&format!("minecraft:{name}"))
            .unwrap();
        game.handle_packet(C::AddEntity(play::AddEntity {
            id,
            uuid: id as u128,
            kind,
            position: [f64::from(id - 41), 64.0, f64::from(id - 41)],
            velocity: [0.0; 3],
            pitch: 0,
            yaw: 0,
            head_yaw: 0,
            data: 0,
        }))
        .unwrap();
    }
    // `client_riding_changed`: once for getting on, not for the same list again, and once for
    // getting off, each with where the rider was.
    let told = std::sync::Arc::<std::sync::Mutex<Vec<_>>>::default();
    let riding = || {
        vec![mod_api::ModEntry::new(
            "riding",
            Box::new(Riding(told.clone())),
        )]
    };
    mod_platform::testing::with_mods(riding().into(), || {
        for passengers in [&[43][..], &[43], &[], &[43]] {
            game.remote_set_passengers(41, passengers);
        }
    });
    let at = [2.0, 64.0, 2.0];
    let (on, off) = ((43, Some(41), None, at), (43, None, Some(41), at));
    assert_eq!(std::mem::take(&mut *told.lock().unwrap()), [on, off, on]);
    assert!(
        game.mobs[0].extra.sits(),
        "vanilla draws every passenger sitting"
    );
    let poses = |ids: &[i32]| {
        C::CustomPayload(CustomPayload {
            channel: horizon_protocol::rider_poses::CHANNEL.into(),
            data: horizon_protocol::rider_poses::encode(ids),
        })
    };
    game.handle_packet(poses(&[43])).unwrap();
    assert!(!game.mobs[0].extra.sits(), "the server stood it up");
    game.handle_packet(poses(&[])).unwrap();
    assert!(game.mobs[0].extra.sits());
    // The mount itself removed, with no empty passengers list first: Entity.setRemoved lets its
    // riders off, this client's own player too, which the server tells it nothing else about.
    let me = game.remote.as_ref().unwrap().entity_id;
    let start = horizon_core::geometry::Vec3::new(7.0, 64.0, 7.0);
    game.player = Some(horizon_client::motion::PlayerMotion::new(game.motion, start).unwrap());
    game.remote_set_passengers(41, &[43, me]);
    let feet = game.player.as_ref().unwrap().position;
    let feet = [feet.x, feet.y, feet.z];
    mod_platform::testing::with_mods(riding().into(), || {
        game.handle_packet(C::RemoveEntities(play::RemoveEntities { ids: vec![41] }))
            .unwrap();
    });
    let mut off = [(43, None, Some(41), at), (me as u32, None, Some(41), feet)];
    off.sort_unstable_by_key(|change| change.0);
    assert_eq!(*told.lock().unwrap(), off);
    assert!(!game.mobs[0].extra.sits());
}
