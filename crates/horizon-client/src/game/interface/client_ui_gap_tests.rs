//! The client UI gap APIs through the mod API: the HUD text reads, the creative screen's tab,
//! screen post effects, sprite animations, advancement progress, the connect, mouse look and
//! shadow hooks and the server list status.
use super::*;
use mod_api::{
    Flow, Hooks,
    prelude::{ClientRenderClientHost, ClientViewClientHost},
};
use std::sync::{Arc, Mutex};

/// What the probe mod heard and what it answers.
#[derive(Clone, Default)]
struct Probe {
    heard: Arc<Mutex<Vec<String>>>,
    cancel_connect: Arc<Mutex<bool>>,
    cancel_look: Arc<Mutex<bool>>,
    cancel_turn: Arc<Mutex<bool>>,
    shadow: Arc<Mutex<Option<(f32, f32, bool)>>>,
}
impl Probe {
    fn say(&self, line: String) {
        self.heard.lock().unwrap().push(line);
    }
    fn heard(&self) -> Vec<String> {
        std::mem::take(&mut self.heard.lock().unwrap())
    }
}
#[mod_api::__subscriptions]
impl Hooks for Probe {
    fn creative_search_refreshed(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::CreativeSearchRefreshedEvent<'_>,
    ) {
        self.say(format!("search {:?} {}", event.query, event.items.len()));
        event.items.reverse();
    }
    fn creative_tab_selected(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::CreativeTabSelectedEvent<'_>,
    ) {
        self.say(format!("tab {} from {:?}", event.tab, event.previous));
    }
    fn client_advancements_updated(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ClientAdvancementsUpdatedEvent<'_>,
    ) {
        let names = |ids: &[mod_api::Identifier]| {
            ids.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(",")
        };
        self.say(format!(
            "advancements +{} ~{} -{}",
            names(event.added),
            names(event.progressed),
            names(event.removed)
        ));
    }
    fn client_connecting(
        &self,
        _: &mut dyn mod_api::ClientHost,
        event: &mut mod_api::ClientConnectingEvent<'_>,
    ) -> Flow {
        self.say(format!(
            "connecting {} {} {}",
            event.address, event.name, event.quick_play
        ));
        if *self.cancel_connect.lock().unwrap() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
    fn mouse_look_delta(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::MouseLookDeltaEvent,
    ) {
        self.say(format!("look {} {}", event.dx, event.dy));
        event.cancel = *self.cancel_look.lock().unwrap();
    }
    fn player_look_turn(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::PlayerLookTurnEvent,
    ) {
        event.cancel = *self.cancel_turn.lock().unwrap();
        if event.cancel {
            self.say(format!("turn {:.4} {:.4}", event.x, event.y));
        }
    }
    fn entity_shadow(&self, _: &dyn mod_api::ClientHost, event: &mut mod_api::EntityShadowEvent) {
        if let Some((radius, opacity, cancel)) = *self.shadow.lock().unwrap() {
            event.radius = radius;
            event.opacity = opacity;
            event.cancel = cancel;
        }
    }
    fn server_status_received(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ServerStatusReceivedEvent<'_>,
    ) {
        self.say(format!(
            "status {} {} {} {:?} {}",
            event.address,
            event.status.version,
            event.status.protocol,
            event.status.players,
            event.status.extra.is_some()
        ));
    }
}

fn with_probe(probe: Probe, test: impl FnOnce(&mut Game<'_>)) {
    let mods: mod_api::Mods = vec![mod_api::ModEntry::new("ui_gaps", Box::new(probe))].into();
    crate::game::api_values::install_parts(&mods).unwrap();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(test)
    });
}

fn id(text: &str) -> mod_api::Identifier {
    mod_api::Identifier::parse(text).unwrap()
}

/// `Gui.overlayMessageString` and `toolHighlightTimer`: the action bar text while its time runs,
/// and the ticks the held item's name has left.
#[test]
#[ignore = "daily"]
fn the_action_bar_text_and_the_held_name_ticks_are_readable() {
    with_probe(Probe::default(), |game| {
        assert_eq!(
            ClientViewClientHost::action_bar_message(game).unwrap(),
            None
        );
        assert_eq!(ClientViewClientHost::selected_item_name_ticks(game), 0);
        game.titles
            .set_overlay(horizon_client::text::Text::literal("Hello"), false);
        let shown = ClientViewClientHost::action_bar_message(game)
            .unwrap()
            .unwrap();
        assert_eq!(shown, mod_api::Text::literal("Hello"));
        game.titles.overlay_time = 0;
        assert_eq!(
            ClientViewClientHost::action_bar_message(game).unwrap(),
            None
        );
        game.tool_highlight.timer = 17;
        assert_eq!(ClientViewClientHost::selected_item_name_ticks(game), 17);
        game.tool_highlight.timer = -3;
        assert_eq!(ClientViewClientHost::selected_item_name_ticks(game), 0);
    });
}

/// `CreativeModeInventoryScreen.selectedTab`, `selectTab` and `destroyItemSlot`: the read, the
/// select (which the hook hears once, with the tab before), and the bin's hover.
#[test]
#[ignore = "daily"]
fn a_mod_reads_selects_and_hears_the_creative_tab_and_the_destroy_slot() {
    let probe = Probe::default();
    let heard = probe.clone();
    with_probe(probe, |game| {
        assert_eq!(ClientViewClientHost::creative_selected_tab(game), None);
        assert!(!ClientViewClientHost::creative_select_tab(
            game,
            &id("minecraft:building_blocks")
        ));
        game.creative_screen = horizon_client::creative::Creative::from_json(&serde_json::json!({
            "tabs": [
                {"id": "minecraft:building_blocks", "type": "CATEGORY",
                 "items": ["{count:1,id:\"minecraft:stone\"}"]},
                {"id": "minecraft:inventory", "type": "INVENTORY"}
            ]
        }))
        .unwrap();
        game.screen = Screen::Creative;
        // The survival inventory tab, which has the bin.
        game.creative_screen.select(1);
        let inventory = id("minecraft:inventory");
        let blocks = id("minecraft:building_blocks");
        assert_eq!(
            ClientViewClientHost::creative_selected_tab(game),
            Some(inventory.clone())
        );
        assert!(ClientViewClientHost::creative_select_tab(game, &blocks));
        assert_eq!(
            ClientViewClientHost::creative_selected_tab(game),
            Some(blocks.clone())
        );
        // The bin shows on the inventory tab only.
        assert!(!ClientViewClientHost::creative_destroy_slot_hovered(game));
        assert!(ClientViewClientHost::creative_select_tab(game, &inventory));
        assert_eq!(
            ClientViewClientHost::creative_selected_tab(game),
            Some(inventory.clone())
        );
        // Selecting the shown tab again changes nothing; a tab the screen lacks is refused.
        assert!(ClientViewClientHost::creative_select_tab(game, &inventory));
        assert!(!ClientViewClientHost::creative_select_tab(
            game,
            &id("minecraft:nothing")
        ));
        assert_eq!(
            heard.heard(),
            [
                "tab minecraft:building_blocks from Some(\"minecraft:inventory\")",
                "tab minecraft:inventory from Some(\"minecraft:building_blocks\")"
            ]
        );
        let (w, h) = game.gui_size();
        let (ox, oy) = (
            ((w - Creative::WIDTH) / 2.0).trunc(),
            ((h - Creative::HEIGHT) / 2.0).trunc(),
        );
        let (bx, by) = Creative::TRASH_POSITION;
        game.cursor = (ox + bx + 8.0, oy + by + 8.0);
        assert!(ClientViewClientHost::creative_destroy_slot_hovered(game));
        game.cursor = (ox + bx - 1.0, oy + by + 8.0);
        assert!(!ClientViewClientHost::creative_destroy_slot_hovered(game));
    });
}

/// `CreativeModeInventoryScreen.refreshSearchResults`: a new search list is told once, with its
/// query, before the grid shows it, and the grid shows the mod's answer.
#[test]
#[ignore = "daily"]
fn a_mod_hears_and_reorders_the_creative_search_results() {
    let probe = Probe::default();
    let heard = probe.clone();
    with_probe(probe, |game| {
        let stack = |id: &str| format!("{{count:1,id:\"minecraft:{id}\"}}");
        game.creative_screen = horizon_client::creative::Creative::from_json(&serde_json::json!({
            "tabs": [
                {"id": "minecraft:building_blocks", "type": "CATEGORY", "items": [stack("stone")]},
                {"id": "minecraft:search", "type": "SEARCH",
                 "items": [stack("stone"), stack("sandstone"), stack("stone_bricks")],
                 "lines": [["Stone"], ["Sandstone"], ["Stone Bricks"]], "tags": [[], [], []]}
            ]
        }))
        .unwrap();
        game.screen = Screen::Creative;
        game.creative_screen.select(1);
        let mut batch = HudBatch::new([854, 480], game.settings.gui_scale_inputs());
        let shown = |game: &Game<'_>| -> Vec<String> {
            let items = game.creative_screen.items(&game.pack.names);
            items.iter().map(|s| s.item.to_string()).collect()
        };
        game.creative_screen.search.set_value("stone");
        game.draw_creative(&mut batch);
        assert_eq!(heard.heard(), ["search \"stone\" 3"]);
        assert_eq!(
            shown(game),
            [
                "minecraft:stone_bricks",
                "minecraft:sandstone",
                "minecraft:stone"
            ]
        );
        // The same list is not told twice; a new query is.
        game.draw_creative(&mut batch);
        assert!(heard.heard().is_empty());
        game.creative_screen.search.set_value("bricks");
        game.draw_creative(&mut batch);
        assert_eq!(heard.heard(), ["search \"bricks\" 1"]);
        assert_eq!(shown(game), ["minecraft:stone_bricks"]);
    });
}

/// `LightTexture.blockLightRedFlicker`: a mod reads the torch flicker the lightmap uses and sets
/// it, and the next client tick goes on from the value it set.
#[test]
#[ignore = "daily"]
fn a_mod_reads_and_sets_the_block_light_flicker() {
    with_probe(Probe::default(), |game| {
        assert_eq!(
            ClientRenderClientHost::block_light_flicker(game),
            game.fog.block_light_flicker
        );
        ClientRenderClientHost::set_block_light_flicker(game, 0.5);
        assert_eq!(ClientRenderClientHost::block_light_flicker(game), 0.5);
        assert_eq!(game.fog.block_light_flicker, 0.5, "what the lightmap reads");
        ClientRenderClientHost::set_block_light_flicker(game, f32::NAN);
        assert_eq!(ClientRenderClientHost::block_light_flicker(game), 0.5);
        // A tick adds a step under 0.1 either way, then keeps 90%.
        game.fog.tick_flicker();
        let next = ClientRenderClientHost::block_light_flicker(game);
        assert!((next - 0.45).abs() < 0.09 + 1e-6, "{next}");
    });
}

/// `LevelRenderer.cullingFrustum`: with no frame drawn there is no frustum to touch, and a corner
/// that is not a number never does.
#[test]
#[ignore = "daily"]
fn no_box_is_in_the_frustum_before_a_world_frame() {
    with_probe(Probe::default(), |game| {
        assert!(!ClientViewClientHost::frustum_contains_box(
            game, [0.0; 3], [1.0; 3]
        ));
        assert!(!ClientViewClientHost::frustum_contains_box(
            game,
            [f64::NAN; 3],
            [1.0; 3]
        ));
    });
}

/// `GameRenderer.postEffect`: a mod's chain joins the requested ones after the server's, and
/// None takes it away.
#[test]
#[ignore = "daily"]
fn a_mod_sets_and_reads_a_screen_post_effect() {
    with_probe(Probe::default(), |game| {
        let chain = id("ui_gaps:blur");
        assert!(!ClientViewClientHost::set_screen_post_effect(
            game,
            Some(&chain)
        ));
        game.player = Some(
            horizon_client::motion::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::ZERO,
            )
            .unwrap(),
        );
        game.post_effects = vec!["minecraft:server".to_owned()];
        assert_eq!(ClientViewClientHost::screen_post_effect(game), None);
        assert!(ClientViewClientHost::set_screen_post_effect(
            game,
            Some(&chain)
        ));
        assert_eq!(ClientViewClientHost::screen_post_effect(game), Some(chain));
        assert_eq!(
            game.requested_post_effects(),
            ["minecraft:end_of_frame", "minecraft:server", "ui_gaps:blur"]
        );
        assert!(ClientViewClientHost::set_screen_post_effect(game, None));
        assert_eq!(game.requested_post_effects().len(), 2);
    });
}

/// The end of `GameRenderer.render`: a mod's chain over the whole frame needs no world, and is
/// not one of the world's.
#[test]
#[ignore = "daily"]
fn a_mod_sets_a_post_effect_over_the_whole_frame() {
    with_probe(Probe::default(), |game| {
        let chain = id("ui_gaps:warm");
        ClientViewClientHost::set_frame_post_effect(game, Some(&chain));
        assert_eq!(game.frame_post_effect, ["ui_gaps:warm"]);
        assert!(game.requested_post_effects().is_empty());
        let mut set = |bytes: &[u8]| {
            let kept =
                ClientViewClientHost::set_frame_post_effect_uniforms(game, "WarmConfig", bytes);
            let blocks = &game.frame_post_extras.blocks;
            (kept, blocks.get("WarmConfig").cloned())
        };
        let value = 0.5f32.to_le_bytes();
        assert_eq!(set(&value), (true, Some(value.to_vec())));
        assert_eq!(set(&[0; 132]), (false, Some(value.to_vec())));
        assert_eq!(set(&[0; 3]), (false, Some(value.to_vec())));
        assert_eq!(set(&[]), (true, None));
        ClientViewClientHost::set_frame_post_effect(game, None);
        assert!(game.frame_post_effect.is_empty());
    });
}

/// `SpriteContents.AnimatedTexture`: water's frame list and its interpolation flag; a still
/// block has no animation.
#[test]
#[ignore = "daily"]
fn a_mod_reads_the_frames_of_an_animated_sprite() {
    with_probe(Probe::default(), |game| {
        let water = ClientRenderClientHost::sprite_animation(game, "minecraft:block/water_still")
            .expect("water animates");
        assert!(water.frames.len() > 1, "{water:?}");
        assert!(water.frames.iter().all(|f| f.time >= 1));
        assert!(ClientRenderClientHost::sprite_animation(game, "block/stone").is_none());
        assert!(ClientRenderClientHost::sprite_animation(game, "block/not_a_texture").is_none());
    });
}

/// `ClientAdvancements.progress` and `update`: the read follows a packet, and the hook tells
/// which advancements it added, gave progress and removed.
#[test]
#[ignore = "daily"]
fn a_mod_reads_advancement_progress_and_hears_the_update() {
    let probe = Probe::default();
    let heard = probe.clone();
    with_probe(probe, |game| {
        use horizon_protocol::packets::play::{Advancement, UpdateAdvancements};
        let quest = id("ui_gaps:quest");
        assert_eq!(
            ClientViewClientHost::advancement_progress(game, &quest),
            None
        );
        game.remote_advancements(UpdateAdvancements {
            reset: true,
            added: vec![Advancement {
                id: "ui_gaps:quest".to_owned(),
                parent: None,
                display: None,
                requirements: vec![vec!["a".to_owned()], vec!["b".to_owned()]],
                telemetry: false,
                x: 0.0,
                y: 0.0,
            }],
            removed: Vec::new(),
            progress: vec![(
                "ui_gaps:quest".to_owned(),
                vec![("a".to_owned(), Some(1)), ("b".to_owned(), None)],
            )],
            show: false,
        });
        let view = ClientViewClientHost::advancement_progress(game, &quest).unwrap();
        assert!(!view.done);
        assert_eq!(
            view.criteria,
            [("a".to_owned(), true), ("b".to_owned(), false)]
        );
        game.remote_advancements(UpdateAdvancements {
            reset: false,
            added: Vec::new(),
            removed: Vec::new(),
            progress: vec![(
                "ui_gaps:quest".to_owned(),
                vec![("a".to_owned(), Some(1)), ("b".to_owned(), Some(2))],
            )],
            show: false,
        });
        assert!(
            ClientViewClientHost::advancement_progress(game, &quest)
                .unwrap()
                .done
        );
        game.remote_advancements(UpdateAdvancements {
            reset: false,
            added: Vec::new(),
            removed: vec!["ui_gaps:quest".to_owned()],
            progress: Vec::new(),
            show: false,
        });
        assert_eq!(
            ClientViewClientHost::advancement_progress(game, &quest),
            None
        );
        assert_eq!(
            heard.heard(),
            [
                "advancements +ui_gaps:quest ~ui_gaps:quest -",
                "advancements + ~ui_gaps:quest -",
                "advancements + ~ -ui_gaps:quest"
            ]
        );
    });
}

/// `ConnectScreen.startConnecting`: the hook hears the address, name and quick play flag before
/// the socket opens, and a cancel stops the attempt.
#[test]
#[ignore = "daily"]
fn a_mod_hears_and_cancels_a_connect_attempt() {
    let probe = Probe::default();
    let heard = probe.clone();
    *probe.cancel_connect.lock().unwrap() = true;
    with_probe(probe, |game| {
        game.connect_server("play.example.invalid:25565", "Example")
            .unwrap();
        assert!(game.remote.is_none());
        game.connect_quick_play("quick.example.invalid", "Quick")
            .unwrap();
        assert!(game.remote.is_none());
        assert_eq!(
            heard.heard(),
            [
                "connecting play.example.invalid:25565 Example false",
                "connecting quick.example.invalid Quick true"
            ]
        );
    });
}

/// `MouseHandler.accumulatedDX`: the raw movement reaches the hook before the view turns, and a
/// cancel spends it.
#[test]
#[ignore = "daily"]
fn a_mod_hears_and_swallows_the_mouse_look_delta() {
    let probe = Probe::default();
    let heard = probe.clone();
    let cancel = probe.cancel_look.clone();
    let cancel_turn = probe.cancel_turn.clone();
    with_probe(probe, |game| {
        game.player = Some(
            horizon_client::motion::PlayerMotion::new(
                game.motion,
                horizon_core::geometry::Vec3::ZERO,
            )
            .unwrap(),
        );
        assert!(
            !(&*game as &dyn mod_api::ClientHost).pointer_grabbed(),
            "no window grabbed it"
        );
        game.captured = true;
        assert!((&*game as &dyn mod_api::ClientHost).pointer_grabbed());
        game.focused = true;
        game.screen = Screen::Playing;
        game.mouse.add_motion(6.0, -2.0);
        game.apply_mouse_look();
        assert_eq!(heard.heard(), ["look 6 -2"]);
        assert_eq!(game.mouse.accumulated(), (0.0, 0.0));
        *cancel.lock().unwrap() = true;
        let yaw = game.yaw;
        game.mouse.add_motion(30.0, 10.0);
        game.apply_mouse_look();
        assert_eq!(heard.heard(), ["look 30 10"]);
        assert_eq!(game.yaw, yaw, "a canceled movement turns nothing");
        // `Entity.turn`: the sensitivity of 50% is a factor of 1, (0.5 * 0.6 + 0.2)^3 * 8.
        *cancel.lock().unwrap() = false;
        *cancel_turn.lock().unwrap() = true;
        game.mouse.add_motion(6.0, -2.0);
        game.apply_mouse_look();
        assert_eq!(heard.heard(), ["look 6 -2", "turn 6.0000 -2.0000"]);
        assert_eq!(game.yaw, yaw, "a canceled turn turns nothing");
    });
}

/// The server list status as a mod gets it: the ping's answer, kept by address, told once as it
/// arrives and handed to the row decorations.
#[test]
#[ignore = "daily"]
fn a_mod_hears_a_server_status_with_its_extra_fields() {
    let probe = Probe::default();
    let heard = probe.clone();
    with_probe(probe, |game| {
        let record = horizon_client::multiplayer::StatusRecord {
            motd: horizon_client::text::Text::literal("Welcome"),
            version: "1.21".to_owned(),
            protocol: 767,
            players: Some((3, 20)),
            ping_ms: 42,
            extra: Some(horizon_core::nbt::Compound::default()),
        };
        let status = game.server_list_status(record.clone()).unwrap();
        assert_eq!(
            (
                status.version.as_str(),
                status.protocol,
                status.players,
                status.ping_ms
            ),
            ("1.21", 767, Some((3, 20)), 42)
        );
        assert_eq!(status.motd, mod_api::Text::literal("Welcome"));
        game.native_server_status_received("play.example.invalid", &status);
        assert_eq!(
            heard.heard(),
            ["status play.example.invalid 1.21 767 Some((3, 20)) true"]
        );
    });
}

/// Fabric's `FabricCreativeModeInventoryScreen` pages: the page shown, how many there are, and a
/// switch that shows the page and selects its first tab; refused with the screen closed or past
/// the last page.
#[test]
#[ignore = "daily"]
fn a_mod_reads_and_switches_the_creative_page() {
    with_probe(Probe::default(), |game| {
        assert_eq!(ClientViewClientHost::creative_page(game), None);
        assert_eq!(ClientViewClientHost::creative_page_count(game), None);
        assert!(!ClientViewClientHost::creative_set_page(game, 0));
        game.creative_screen = horizon_client::creative::Creative::from_json(&serde_json::json!({
            "tabs": [
                {"id": "minecraft:building_blocks", "type": "CATEGORY",
                 "items": ["{count:1,id:\"minecraft:stone\"}"]},
                {"id": "demo:gadgets", "type": "CATEGORY", "page": 1,
                 "items": ["{count:1,id:\"minecraft:dirt\"}"]}
            ]
        }))
        .unwrap();
        game.screen = Screen::Creative;
        assert_eq!(ClientViewClientHost::creative_page(game), Some(0));
        assert_eq!(ClientViewClientHost::creative_page_count(game), Some(2));
        assert!(ClientViewClientHost::creative_set_page(game, 1));
        assert_eq!(ClientViewClientHost::creative_page(game), Some(1));
        assert_eq!(
            ClientViewClientHost::creative_selected_tab(game),
            Some(id("demo:gadgets"))
        );
        assert!(!ClientViewClientHost::creative_set_page(game, 2));
        assert_eq!(ClientViewClientHost::creative_page(game), Some(1));
    });
}

/// `Hud.nextContextualInfoState`: experience in survival, nothing in creative; a waypoint brings
/// the locator bar, but for the 100 ticks after the experience changed.
#[test]
#[ignore = "daily"]
fn a_mod_reads_which_bar_is_over_the_hotbar() {
    use horizon_protocol::packets::play::{TrackedWaypoint, WaypointId, WaypointTarget};
    use mod_api::ContextualBar as Bar;
    with_probe(Probe::default(), |game| {
        let bar = |game: &Game<'_>| ClientViewClientHost::contextual_bar(game);
        game.creative = false;
        assert_eq!(bar(game), Bar::Experience);
        game.creative = true;
        assert_eq!(bar(game), Bar::Empty);
        game.waypoints.apply(&TrackedWaypoint {
            operation: 0,
            id: WaypointId::Uuid(9),
            style: "minecraft:default".into(),
            color: None,
            target: WaypointTarget::Azimuth(0.0),
        });
        assert_eq!(bar(game), Bar::Locator);
        game.creative = false;
        assert_eq!(bar(game), Bar::Locator);
        game.ticks = 200;
        game.experience_display.2 = game.visual_ticks();
        assert_eq!(bar(game), Bar::Experience);
        game.ticks = 300;
        assert_eq!(bar(game), Bar::Locator);
    });
}

/// `ItemStack.getStyledHoverName`: the rarity's colour under the name's own, and italic for a
/// custom name.
#[test]
#[ignore = "daily"]
fn a_mod_reads_a_stacks_name_with_its_formatting() {
    use crate::game::api_values::TryIntoApi;
    use mod_api::prelude::ItemsClientHost;
    with_probe(Probe::default(), |game| {
        let read = |snbt: &str| {
            let stack = horizon_client::item_data::parse_stack(snbt);
            let stack = stack.unwrap().unwrap().try_into_api().unwrap();
            let plain = ItemsClientHost::hover_name(game, &stack);
            (
                plain,
                ItemsClientHost::hover_name_text(game, &stack).unwrap(),
            )
        };
        let colour = |text: &mod_api::Text| text.style.color.clone();
        let literal = |text: &str| mod_api::text::TextContent::Literal(text.into());
        let (plain, star) = read(r#"{id:"minecraft:nether_star",count:1}"#);
        assert_eq!(star.content, literal(&plain));
        assert_eq!(colour(&star).as_deref(), Some("aqua"));
        assert_ne!(star.style.italic, Some(true));
        let (plain, named) = read(
            r#"{id:"minecraft:stick",count:1,components:{"minecraft:custom_name":{text:"Wand",color:"red",bold:1b}}}"#,
        );
        assert_eq!((plain.as_str(), &named.content), ("Wand", &literal("Wand")));
        assert_eq!(colour(&named).as_deref(), Some("red"));
        assert_eq!(
            (named.style.italic, named.style.bold),
            (Some(true), Some(true))
        );
    });
}

/// `Gui.setOverlayMessage` starts 60 ticks over, the same line sent again included.
#[test]
#[ignore = "daily"]
fn a_mod_reads_the_action_bars_ticks_left() {
    with_probe(Probe::default(), |game| {
        let ticks = |game: &Game<'_>| ClientViewClientHost::action_bar_ticks(game);
        assert_eq!(ticks(game), None);
        let line = horizon_client::text::Text::literal("Hello");
        game.titles.set_overlay(line.clone(), false);
        assert_eq!(ticks(game), Some((60, false)));
        for _ in 0..59 {
            game.titles.tick();
        }
        assert_eq!(ticks(game), Some((1, false)));
        game.titles.set_overlay(line, true);
        assert_eq!(ticks(game), Some((60, true)));
        for _ in 0..60 {
            game.titles.tick();
        }
        assert_eq!(ticks(game), None);
    });
}
