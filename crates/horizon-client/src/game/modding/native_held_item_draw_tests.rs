//! `held_item_draw`: a mod poses, lights, tints, outlines and hides what a hand holds.
use super::Game;
use horizon_client::{items::ItemStack, mesher::Vertex, mobs::Mob};
use horizon_core::geometry::Vec3;
use mod_api::{HeldItemDrawEvent, Hooks, ItemDisplayContext};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Wish {
    lift: f32,
    light: Option<u32>,
    tint: Option<u32>,
    hidden: bool,
    outline: bool,
    asked: Vec<(String, ItemDisplayContext, u32, bool, usize)>,
}
struct Hands(Arc<Mutex<Wish>>);
#[mod_api::__subscriptions]
impl Hooks for Hands {
    fn held_item_draw(&self, host: &dyn mod_api::ClientHost, event: &mut HeldItemDrawEvent<'_>) {
        let mut wish = self.0.lock().unwrap();
        wish.asked.push((
            event.stack.item().id(host),
            event.context,
            event.holder,
            event.off_hand,
            event.quads.len(),
        ));
        event.pose[7] = wish.lift;
        if let Some(light) = wish.light {
            event.light = light;
        }
        if let Some(tint) = wish.tint {
            event.tint = tint;
        }
        event.hidden = wish.hidden;
        if wish.outline {
            for quad in event.quads {
                let uv = [0.0, 0.0, 16.0, 16.0];
                event.draw.quad("block/stone", quad.corners, uv, 0xFF_FFFF);
            }
        }
    }
}

fn with_hands(check: impl FnOnce(&mut Game<'_>, &Mutex<Wish>)) {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "hands",
        Box::new(Hands(wish.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| check(game, &wish));
    });
}

/// A zombie's sword: vanilla's when the mod answers nothing; its quads, drawn again untouched,
/// lie where the sword's own do, whatever the mod does to the sword.
#[test]
#[ignore = "daily"]
fn a_mod_restyles_what_a_mob_holds() {
    with_hands(|game, wish| {
        let zombie = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        let mut zombie = Mob::new(44, zombie, Vec3::new(0.5, 64.0, 0.5), 0.0);
        let hand = horizon_items::equipment::MAINHAND;
        let sword = ItemStack::new("minecraft:iron_sword", 1);
        zombie.extra.set_slot_stack(hand, Some(sword));
        let draw = |game: &Game<'_>| {
            let mut out: Vec<Vertex> = Vec::new();
            let camera = glam::DVec3::new(0.5, 65.0, -4.0);
            game.held_item_geometry(&zombie, camera, 1.0, 0xF0, true, None, &mut out);
            out
        };
        let at = |vs: &[Vertex]| vs.iter().map(|v| v.pos).collect::<Vec<_>>();
        let vanilla = draw(game);
        assert!(!vanilla.is_empty());
        let asked = std::mem::take(&mut wish.lock().unwrap().asked);
        let context = ItemDisplayContext::ThirdPersonRightHand;
        let sword = "minecraft:iron_sword".to_owned();
        assert_eq!(asked, [(sword, context, 44, false, vanilla.len() / 4)]);

        // The outline: the item's own quads, before it.
        wish.lock().unwrap().outline = true;
        let outlined = draw(game);
        assert_eq!(outlined.len(), 2 * vanilla.len());
        for (own, sword) in outlined.iter().zip(&vanilla) {
            for (a, b) in own.pos.iter().zip(sword.pos) {
                assert!((a - b).abs() < 1e-4, "{:?} {:?}", own.pos, sword.pos);
            }
        }
        assert_eq!(at(&outlined[vanilla.len()..]), at(&vanilla));

        *wish.lock().unwrap() = Wish {
            lift: 1.0,
            light: Some(0xF0F0),
            tint: Some(0xFF_0000),
            ..Wish::default()
        };
        let styled = draw(game);
        assert_eq!(styled.len(), vanilla.len());
        let step = |i: usize| {
            let (a, b) = (
                glam::Vec3::from(styled[i].pos),
                glam::Vec3::from(vanilla[i].pos),
            );
            a - b
        };
        // One block along the hand's own y, the same for every corner.
        assert!((step(0).length() - 1.0).abs() < 1e-4);
        assert!((0..styled.len()).all(|i| (step(i) - step(0)).length() < 1e-4));
        assert!(styled.iter().all(|v| v.color & 0xFF_FF00 == 0), "red alone");
        let light = |vs: &[Vertex]| vs[0].light;
        assert_eq!(
            (light(&vanilla), light(&styled)),
            (0xF0, 0xF0F0),
            "sky, then block"
        );

        wish.lock().unwrap().hidden = true;
        assert_eq!(draw(game).len(), 0);
    });
}

/// The inventory's player box and the world draw the same sword; only the box is a screen's.
#[test]
#[ignore = "daily"]
fn a_mod_tells_the_inventorys_player_from_the_worlds() {
    struct Where(Arc<Mutex<Vec<bool>>>);
    #[mod_api::__subscriptions]
    impl Hooks for Where {
        fn held_item_draw(&self, host: &dyn mod_api::ClientHost, _: &mut HeldItemDrawEvent<'_>) {
            self.0.lock().unwrap().push(host.drawing_on_screen());
        }
    }
    let asked: Arc<Mutex<Vec<bool>>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "where",
        Box::new(Where(asked.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| {
            let kind = game.res.player_type().clone().unwrap();
            let mut player = Mob::new(0, kind, Vec3::ZERO, 0.0);
            let sword = ItemStack::new("minecraft:iron_sword", 1);
            let hand = horizon_items::equipment::MAINHAND;
            player.extra.set_slot_stack(hand, Some(sword.clone()));
            let mut out = Vec::new();
            let camera = glam::DVec3::ZERO;
            game.held_item_geometry(&player, camera, 1.0, 0xF0, true, None, &mut out);
            // The window's own player: its hand is the hotbar's.
            game.player_model = Some(player);
            game.inventory[game.selected] = Some(sword);
            let scale = game.settings.gui_scale_inputs();
            let mut batch = horizon_client::hud::HudBatch::new([854, 480], scale);
            game.draw_player_preview(&mut batch, 0.0, 0.0, 49.0, 70.0, 30.0, 0.0625);
            assert_eq!(*asked.lock().unwrap(), [false, true]);
            assert!(!game.drawing_on_screen(), "put back after the box");
        });
    });
}
