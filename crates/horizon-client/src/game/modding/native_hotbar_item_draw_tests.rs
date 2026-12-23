//! `hotbar_item_draw` and `local_inventory_slot`.
use super::Game;
use horizon_client::{hud::HudBatch, items::ItemStack};
use mod_api::{HookId, Hooks, HotbarItemDrawEvent};
use std::sync::{Arc, Mutex};

const SIZE: [u32; 2] = [320, 240];

#[derive(Default)]
struct Wish {
    still: bool,
    grow: Option<f32>,
    shift: [f32; 2],
    hidden: bool,
    under: bool,
    asked: Vec<(u32, Option<String>, bool, [f32; 2], f32)>,
}
struct Bar(Arc<Mutex<Wish>>);
#[mod_api::__subscriptions]
impl Hooks for Bar {
    fn hotbar_item_draw(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut HotbarItemDrawEvent<'_>,
    ) {
        let mut wish = self.0.lock().unwrap();
        let stack = event.stack.map(|s| s.item().id(host));
        wish.asked
            .push((event.slot, stack, event.selected, event.at, event.pop));
        if wish.still {
            event.pop = 0.0;
        }
        if let Some(scale) = wish.grow {
            event.scale = scale;
        }
        *event.offset = wish.shift;
        event.hidden = wish.hidden;
        if wish.under {
            let [x, y] = event.at;
            event.draw.fill([x, y, 16.0, 16.0], 0xFF00_FF00);
        }
    }
}

fn with_bar(check: impl FnOnce(&mut Game<'_>, &Mutex<Wish>)) {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new("bar", Box::new(Bar(wish.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| check(game, &wish));
    });
}

/// `Hud.extractSlot`: `squeeze = 1 + pop / 5`, the model scaled by `(1 / squeeze,
/// (squeeze + 1) / 2)` about (8, 12) of its slot: at 5, half as wide and half again as tall.
#[test]
#[ignore = "daily"]
fn a_mod_scales_moves_and_replaces_a_hotbar_item() {
    with_bar(|game, wish| {
        assert!(mod_api::__private::listened(HookId::HotbarItemDraw));
        let stick = ItemStack::new("minecraft:stick", 1);
        game.selected = 2;
        let draw = |game: &Game<'_>, stack: Option<&ItemStack>| {
            let mut batch = HudBatch::scratch(SIZE);
            game.draw_hotbar_item(&mut batch, 2, stack, [100, 50], 0.0);
            batch.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()
        };
        let still = draw(game, Some(&stick));
        assert!(!still.is_empty());
        let asked = std::mem::take(&mut wish.lock().unwrap().asked);
        let stack = Some("minecraft:stick".to_owned());
        assert_eq!(asked, [(2, stack, true, [100.0, 50.0], 0.0)]);
        let about = |at: [f32; 2], scale: [f32; 2], shift: [f32; 2]| {
            let place = move |p: &[f32; 2]| {
                std::array::from_fn::<f32, 2, _>(|i| at[i] + (p[i] - at[i]) * scale[i] + shift[i])
            };
            still.iter().map(place).collect::<Vec<_>>()
        };
        let same = |a: &[[f32; 2]], b: &[[f32; 2]]| {
            assert_eq!(a.len(), b.len());
            for (a, b) in a.iter().zip(b) {
                assert!(
                    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3,
                    "{a:?} {b:?}"
                );
            }
        };

        // Just picked up: vanilla's squeeze, or none when the mod takes it over.
        game.hotbar_pop[2] = 5;
        same(
            &draw(game, Some(&stick)),
            &about([108.0, 62.0], [0.5, 1.5], [0.0; 2]),
        );
        wish.lock().unwrap().still = true;
        same(&draw(game, Some(&stick)), &still);
        // Twice as big about the slot's middle, 3 right and 1 up.
        (wish.lock().unwrap().grow, wish.lock().unwrap().shift) = (Some(2.0), [3.0, -1.0]);
        let grown = about([108.0, 58.0], [2.0, 2.0], [3.0, -1.0]);
        same(&draw(game, Some(&stick)), &grown);

        *wish.lock().unwrap() = Wish {
            hidden: true,
            under: true,
            ..Wish::default()
        };
        let own = draw(game, Some(&stick));
        assert!(!own.is_empty());
        assert!(own.iter().all(|p| (100.0..=116.0).contains(&p[0])));
        // An emptied slot is asked about too, to shrink out what it held.
        assert_eq!(draw(game, None), own);
        assert_eq!(wish.lock().unwrap().asked.last().unwrap().1, None);
    });
}

#[test]
#[ignore = "daily"]
fn a_client_reads_its_inventory_slot_by_slot() {
    with_bar(|game, _| {
        let motion = horizon_client::motion::PlayerMotion::new(
            game.motion,
            horizon_core::geometry::Vec3::new(0.5, 64.0, 0.5),
        );
        game.player = Some(motion.unwrap());
        game.inventory.fill(None);
        game.inventory[3] = Some(ItemStack::new("minecraft:diamond", 5));
        game.inventory[35] = Some(ItemStack::new("minecraft:stick", 2));
        game.armor[0] = Some(ItemStack::new("minecraft:iron_helmet", 1));
        game.armor[3] = Some(ItemStack::new("minecraft:iron_boots", 1));
        game.offhand = Some(ItemStack::new("minecraft:shield", 1));
        let host: &dyn mod_api::ClientHost = &*game;
        let held = |slot| {
            let stack = host.local_inventory_slot(slot)?;
            Some((stack.item().id(host), stack.count()))
        };
        let is = |item: &str, count| Some((format!("minecraft:{item}"), count));
        assert_eq!(held(3), is("diamond", 5));
        assert_eq!(held(35), is("stick", 2));
        // `Inventory.EQUIPMENT_SLOT_MAPPING`: 36 the feet, 39 the head, 40 the off hand.
        assert_eq!(held(36), is("iron_boots", 1));
        assert_eq!(held(39), is("iron_helmet", 1));
        assert_eq!(held(40), is("shield", 1));
        assert_eq!([held(0), held(37), held(41)], [None, None, None]);
    });
}

/// Twice the item, with its count left at its own size and place.
struct Grown;
#[mod_api::__subscriptions]
impl Hooks for Grown {
    fn hotbar_item_draw(&self, _: &dyn mod_api::ClientHost, event: &mut HotbarItemDrawEvent<'_>) {
        event.scale = 2.0;
        event.decorations_scale = 0.5;
    }
}

#[test]
#[ignore = "daily"]
fn a_mod_grows_a_hotbar_item_and_not_its_count() {
    let mods = vec![mod_api::ModEntry::new("grown", Box::new(Grown))].into();
    super::native_entity_refs::tests::with_client_game(|game| {
        let draw = |count| {
            let mut batch = HudBatch::scratch(SIZE);
            let stack = ItemStack::new("minecraft:stick", count);
            game.draw_hotbar_item(&mut batch, 2, Some(&stack), [100, 50], 0.0);
            batch.vertices.iter().map(|v| v.pos).collect::<Vec<_>>()
        };
        // One stick draws no count: what comes after its model is the count of five.
        let (model, plain) = (draw(1).len(), draw(5));
        assert!(plain.len() > model);
        let grown = mod_platform::testing::with_mods(mods, || draw(5));
        assert_eq!(grown.len(), plain.len());
        for (i, (a, b)) in plain.iter().zip(&grown).enumerate() {
            let scale = if i < model { 2.0 } else { 1.0 };
            for (axis, centre) in [108.0, 58.0].into_iter().enumerate() {
                let expected = centre + (a[axis] - centre) * scale;
                assert!((b[axis] - expected).abs() < 1e-3, "{i}: {a:?} {b:?}");
            }
        }
    });
}
