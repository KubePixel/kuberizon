//! Render data mods attach at extraction (`ExtractLevelRenderStateEvent`,
//! `RegisterRenderStateModifiersEvent`) is read by the same frame's draws.
use super::Game;
use horizon_client::mesher::Vertex;
use mod_api::Hooks;
use std::sync::{Arc, Mutex};

/// What the draw hook read: (entity id, its data, the level's data).
type Read = Vec<(u32, Option<i64>, Option<String>)>;

struct Probe(Arc<Mutex<Read>>);

#[mod_api::__subscriptions]
impl Hooks for Probe {
    fn extract_level_render_state(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ExtractLevelRenderStateEvent<'_>,
    ) {
        event.data.set("probe:sky", "red".to_string());
    }
    fn extract_entity_render_state(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ExtractEntityRenderStateEvent<'_>,
    ) {
        event.data.set("probe:id", i64::from(event.entity.id) * 2);
    }
    fn render_living_pre(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::RenderLivingPreEvent<'_>,
    ) -> mod_api::Flow {
        let own = match event.draw.render_data("probe:id") {
            Some(mod_api::RenderValue::Int(v)) => Some(v),
            _ => None,
        };
        let level = match event.draw.level_render_data("probe:sky") {
            Some(mod_api::RenderValue::Text(v)) => Some(v),
            _ => None,
        };
        self.0.lock().unwrap().push((event.entity.id, own, level));
        mod_api::Flow::Continue
    }
}

#[test]
#[ignore = "daily"]
fn data_set_at_extraction_is_read_by_the_same_frames_draw() {
    let read: Arc<Mutex<Read>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "probe",
        Box::new(Probe(read.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game: &mut Game<'_>| {
            game.mobs.clear();
            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
            game.mobs
                .push(horizon_client::mobs::Mob::new(91, kind, at, 0.0));
            let camera = glam::DVec3::new(0.5, 64.0, -4.5);
            game.extract_level_render_state(camera.to_array(), 1.0);
            game.prepare_entity_culling(glam::DVec3::ZERO);
            let mut out: Vec<Vertex> = Vec::new();
            game.mob_geometry(camera, 1.0, &mut out);
        });
    });
    assert_eq!(
        *read.lock().unwrap(),
        [(91, Some(182), Some("red".to_string()))]
    );
}

/// The typed reads (`getRenderData`, `getRenderDataOrThrow`, `getRenderDataOrDefault` with a
/// `ContextKey`) answer from what the extraction stored, and what a mod computes from them is what
/// the same frame's draw reads back.
struct Typed(Arc<Mutex<Vec<Option<String>>>>);

const GLOW: mod_api::RenderKey<f32> = mod_api::RenderKey::new("typed:glow");
const MISSING: mod_api::RenderKey<i32> = mod_api::RenderKey::new("typed:missing");

#[mod_api::__subscriptions]
impl Hooks for Typed {
    fn extract_level_render_state(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ExtractLevelRenderStateEvent<'_>,
    ) {
        event.data.set_key(GLOW, 0.5);
        let summary = format!(
            "{:?}|{:?}|{}|{}",
            event.data.get_key(GLOW),
            event.data.get_key(MISSING),
            event.data.get_key_or_throw(GLOW),
            event.data.get_key_or(MISSING, -1),
        );
        event.data.set("typed:summary", summary);
    }
    fn render_living_pre(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::RenderLivingPreEvent<'_>,
    ) -> mod_api::Flow {
        let text = match event.draw.level_render_data("typed:summary") {
            Some(mod_api::RenderValue::Text(v)) => Some(v),
            _ => None,
        };
        self.0.lock().unwrap().push(text);
        mod_api::Flow::Continue
    }
}

#[test]
#[ignore = "daily"]
fn typed_render_data_reads_feed_what_the_frames_draw_reads() {
    let read: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new("typed", Box::new(Typed(read.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game: &mut Game<'_>| {
            game.mobs.clear();
            let kind = game.res.mob_types().get("minecraft:zombie").unwrap().clone();
            let at = horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5);
            game.mobs.push(horizon_client::mobs::Mob::new(92, kind, at, 0.0));
            let camera = glam::DVec3::new(0.5, 64.0, -4.5);
            game.extract_level_render_state(camera.to_array(), 1.0);
            game.prepare_entity_culling(glam::DVec3::ZERO);
            let mut out: Vec<Vertex> = Vec::new();
            game.mob_geometry(camera, 1.0, &mut out);
        });
    });
    assert_eq!(
        *read.lock().unwrap(),
        [Some("Some(0.5)|None|0.5|-1".to_string())]
    );
}

/// Block entity render data (`FabricRenderState` on `BlockEntityRenderState`): what a listener sets
/// at extraction is what the block entity's renderer reads in that frame, and a frame where it sets
/// nothing reads nothing.
const SHRINE: &str = "bedata:shrine";
static WRITE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SUBMITTED: Mutex<Vec<Option<i64>>> = Mutex::new(Vec::new());

struct Shrine;
#[mod_api::horizon_part]
impl mod_api::BlockPart for Shrine {}
#[mod_api::horizon_part]
impl mod_api::BlockEntityPart for Shrine {
    fn block_entity_submit(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::BlockEntitySubmitEvent<'_>,
    ) {
        let read = match event.draw.render_data("bedata:x") {
            Some(mod_api::RenderValue::Int(v)) => Some(v),
            _ => None,
        };
        SUBMITTED.lock().unwrap().push(read);
    }
}

struct BlockEntityData;

#[mod_api::__subscriptions]
impl Hooks for BlockEntityData {
    fn register(&self, r: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        let shrine = r.block_entity_type("shrine").blocks(&[SHRINE]).build();
        r.block_entity_part(&shrine, Shrine).unwrap();
    }
    fn blocks(&self, _: &mod_api::RegistrationContext, event: &mut mod_api::BlocksEvent<'_>) {
        event
            .blocks
            .push(mod_api::Block::new(SHRINE, "minecraft:stone"));
    }
    fn extract_block_entity_render_state(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ExtractBlockEntityRenderStateEvent<'_>,
    ) {
        assert_eq!(event.block, SHRINE);
        if WRITE.load(std::sync::atomic::Ordering::Relaxed) {
            event.data.set("bedata:x", i64::from(event.pos[0]) * 3);
        }
    }
}

#[test]
#[ignore = "daily"]
fn block_entity_data_set_at_extraction_is_read_by_its_renderer_that_frame_only() {
    use crate::game::execution_role::ExecutionRole;
    use crate::game::native_entity_refs::tests::{run_fresh_cases, with_game_role};
    use horizon_client::containers::{BlockEntity, ModBlockEntity, ModBlockEntityFields};
    if run_fresh_cases(
        "game::native_render_data_tests::block_entity_data_set_at_extraction_is_read_by_its_renderer_that_frame_only",
        "HORIZON_BLOCK_ENTITY_RENDER_DATA_CHILD",
        &["game"],
    ) {
        return;
    }
    let mods: mod_api::Mods =
        vec![mod_api::ModEntry::new("bedata", Box::new(BlockEntityData))].into();
    mod_platform::__private::install(mods.clone());
    crate::game::api_values::install_parts(&mods).unwrap();
    let base = std::path::PathBuf::from(std::env::var_os("HORIZON_TEST_RESOURCES").unwrap());
    let root = crate::game::mods::content_root(&base, &Default::default())
        .unwrap()
        .prepared()
        .to_path_buf();
    with_game_role(root, ExecutionRole::Client, |game| {
        game.options.execution_role = ExecutionRole::Client;
        game.world.chunks.insert(
            (0, 0),
            Arc::new(horizon_client::chunk::Chunk::empty(0, 0)),
        );
        let state = game.pack.assets.registry.default_state(SHRINE).unwrap();
        let pos = [5, 64, 5];
        game.world.set(pos[0], pos[1], pos[2], state).unwrap();
        let entity = ModBlockEntity::new(SHRINE.into(), ModBlockEntityFields::default());
        game.world
            .block_entities
            .insert((pos[0], pos[1], pos[2]), BlockEntity::Mod(Box::new(entity)));
        let blocks = [(pos, state.0)];
        let frame = |game: &Game<'_>| {
            let mut out: Vec<Vertex> = Vec::new();
            game.mod_block_entity_geometry(
                blocks.iter(),
                glam::DVec3::new(5.5, 64.5, 0.5),
                0.0,
                &mut out,
            );
        };
        WRITE.store(true, std::sync::atomic::Ordering::Relaxed);
        frame(game);
        WRITE.store(false, std::sync::atomic::Ordering::Relaxed);
        frame(game);
    });
    assert_eq!(*SUBMITTED.lock().unwrap(), [Some(15), None]);
}

/// Clears `leashStates` of mob 91 and boat 93 while `hide` is set.
struct HideLeash(Arc<std::sync::atomic::AtomicBool>);

#[mod_api::__subscriptions]
impl Hooks for HideLeash {
    fn extract_entity_render_state(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ExtractEntityRenderStateEvent<'_>,
    ) {
        event.hide_leash =
            matches!(event.entity.id, 91 | 93) && self.0.load(std::sync::atomic::Ordering::Relaxed);
    }
}

/// `hide_leash` drops one mob's vanilla lead from the frame (its 24 segments, both faces, two
/// strips: 384 vertices) and leaves the other leashed mob's.
#[test]
#[ignore = "daily"]
fn a_modifier_hides_one_mobs_vanilla_lead() {
    let hide = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mods = vec![mod_api::ModEntry::new(
        "hide_leash",
        Box::new(HideLeash(hide.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game: &mut Game<'_>| {
            game.mobs.clear();
            let kind = game
                .res
                .mob_types()
                .get("minecraft:zombie")
                .unwrap()
                .clone();
            for (id, x) in [(91, 0.5), (92, 3.5)] {
                let at = horizon_core::geometry::Vec3::new(x, 64.0, 0.5);
                let mut mob = horizon_client::mobs::Mob::new(id, kind.clone(), at, 0.0);
                mob.extra.leash = Some(horizon_client::mobs::leash::Holder::Knot([2, 65, 2]));
                game.mobs.push(mob);
            }
            let camera = glam::DVec3::new(0.5, 64.0, -4.5);
            let lead = |game: &mut Game<'_>| {
                game.prepare_entity_culling(glam::DVec3::ZERO);
                let mut out: Vec<Vertex> = Vec::new();
                game.leash_geometry(camera, 1.0, &mut out);
                out.len()
            };
            let both = lead(game);
            hide.store(true, std::sync::atomic::Ordering::Relaxed);
            let one = lead(game);
            assert_eq!(both - one, 384);
            // A boat's lead goes the same way.
            let at = horizon_core::geometry::Vec3::new(-2.5, 64.0, 0.5);
            let mut boat = crate::game::boats::Boat::new(93, "oak".into(), at, 0.0);
            boat.leash = Some(horizon_client::mobs::leash::Holder::Knot([2, 65, 2]));
            game.boats.push(boat);
            assert_eq!(lead(game), one, "hidden");
            hide.store(false, std::sync::atomic::Ordering::Relaxed);
            assert_eq!(lead(game), both + 384);
        });
    });
}
