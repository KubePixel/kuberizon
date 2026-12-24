//! `skull_draw` on placed and worn heads, and the skin reads (`skin_pixels`, `head_item_skin`).
use super::Game;
use horizon_client::{items::ItemStack, mesher::Vertex, mobs::Mob};
use horizon_core::geometry::Vec3;
use mod_api::{Hooks, SkullDrawEvent, prelude::ClientRenderClientHost};
use std::sync::{Arc, Mutex};

const STEVE: &str = "entity/player/slim/steve";

#[derive(Default)]
struct Wish {
    hat: bool,
    all: bool,
    quad: bool,
    asked: Vec<(String, String, Option<[i32; 3]>, Option<u32>)>,
}
struct Layers(Arc<Mutex<Wish>>);
#[mod_api::__subscriptions]
impl Hooks for Layers {
    fn skull_draw(&self, _: &dyn mod_api::ClientHost, event: &mut SkullDrawEvent<'_>) {
        let mut wish = self.0.lock().unwrap();
        wish.asked.push((
            event.kind.to_owned(),
            event.skin.to_owned(),
            event.pos,
            event.wearer,
        ));
        (event.hat_hidden, event.hidden) = (wish.hat, wish.all);
        if wish.quad {
            // The top of the head's cube.
            let top = [
                [-0.25, -0.5, -0.25],
                [-0.25, -0.5, 0.25],
                [0.25, -0.5, 0.25],
                [0.25, -0.5, -0.25],
            ];
            event
                .draw
                .quad(event.skin, top, [8.0, 0.0, 16.0, 8.0], 0xFF_FFFF);
        }
    }
}

fn with_layers(check: impl FnOnce(&mut Game<'_>, &Mutex<Wish>)) {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "layers",
        Box::new(Layers(wish.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| check(game, &wish));
    });
}

/// A worn player head is a cube and its hat; the mod sees who wears it and its default skin,
/// takes the hat or all of it out, and draws on the model.
#[test]
#[ignore = "daily"]
fn a_mod_replaces_the_hat_of_a_worn_head() {
    with_layers(|game, wish| {
        let zombie = game
            .res
            .mob_types()
            .get("minecraft:zombie")
            .unwrap()
            .clone();
        let mut zombie = Mob::new(31, zombie, Vec3::new(0.5, 64.0, 0.5), 0.0);
        let head = ItemStack::new("minecraft:player_head", 1);
        zombie
            .extra
            .set_slot_stack(horizon_items::equipment::HEAD, Some(head));
        let draw = |game: &Game<'_>| {
            let mut out = Vec::new();
            let camera = glam::DVec3::new(0.5, 65.0, -4.0);
            game.head_item_geometry(&zombie, camera, 1.0, 0xF0, true, &mut out);
            out.iter().map(|v: &Vertex| v.pos).collect::<Vec<_>>()
        };
        let vanilla = draw(game);
        assert_eq!(vanilla.len(), 48);
        let asked = std::mem::take(&mut wish.lock().unwrap().asked);
        assert_eq!(asked, [("player".into(), STEVE.into(), None, Some(31))]);
        wish.lock().unwrap().hat = true;
        assert_eq!(draw(game), vanilla[..24], "the head without its hat");
        *wish.lock().unwrap() = Wish {
            all: true,
            quad: true,
            ..Wish::default()
        };
        let own = draw(game);
        assert_eq!(own.len(), 4);
        for corner in own {
            let close = |v: &&[f32; 3]| v.iter().zip(corner).all(|(a, b)| (a - b).abs() < 1e-4);
            assert!(
                vanilla[..24].iter().any(|v| close(&v)),
                "a corner of vanilla's cube"
            );
        }
    });
}

/// `SkullBlockRenderer`: a head placed on the ground stands at the block's centre, 8 pixels tall.
#[test]
#[ignore = "daily"]
fn a_mod_draws_on_a_placed_head() {
    with_layers(|game, wish| {
        let state = game
            .pack
            .assets
            .registry
            .default_state("minecraft:skeleton_skull");
        let state = state.unwrap();
        let mut out = vec![<Vertex as bytemuck::Zeroable>::zeroed(); 24];
        wish.lock().unwrap().quad = true;
        let camera = glam::DVec3::new(3.0, 64.0, 5.0);
        let pos = [3, 64, 5];
        game.mod_vanilla_block_entity(pos, state.0, 0, camera, 1.0, &mut out);
        let asked = std::mem::take(&mut wish.lock().unwrap().asked);
        let skin = "entity/skeleton/skeleton";
        assert_eq!(asked, [("skeleton".into(), skin.into(), Some(pos), None)]);
        assert_eq!(out.len(), 28);
        for v in &out[24..] {
            assert!((v.pos[1] - 0.5).abs() < 1e-4, "{:?}", v.pos);
            assert!((0.2499..0.7501).contains(&v.pos[0]) && (0.2499..0.7501).contains(&v.pos[2]));
        }
        wish.lock().unwrap().all = true;
        game.mod_vanilla_block_entity(pos, state.0, 0, camera, 1.0, &mut out);
        assert_eq!(out.len(), 4, "only the mod's quad is left");
    });
}

/// `GuiGraphicsExtractor.item` read back: a flat item is its texture, texel for texel; a block is
/// its lit model, clear in the corners; and nothing for no item or no size.
#[test]
#[ignore = "daily"]
fn a_mod_reads_an_items_picture() {
    with_layers(|game, _| {
        let stack =
            |id| mod_api::ItemStack::new(mod_api::__private::item_key(id).unwrap(), 1).unwrap();
        let root = std::env::var("HORIZON_TEST_RESOURCES").unwrap();
        let file = format!("{root}/assets/minecraft/textures/item/diamond.png");
        let (_, _, texture) =
            horizon_client::hud::decode_bytes(&std::fs::read(file).unwrap()).unwrap();
        let host: &dyn ClientRenderClientHost = &*game;
        let diamond = host.item_pixels(&stack("minecraft:diamond"), 16).unwrap();
        assert_eq!(diamond.len(), 16 * 16 * 4);
        let texel = |pixels: &[u8], at: usize| <[u8; 4]>::try_from(&pixels[at * 4..][..4]).unwrap();
        for at in 0..256 {
            let (drawn, wanted) = (texel(&diamond, at), texel(&texture, at));
            assert_eq!(drawn[3], wanted[3], "{at}");
            if wanted[3] != 0 {
                for c in 0..3 {
                    assert!(
                        drawn[c].abs_diff(wanted[c]) <= 1,
                        "{at}: {drawn:?} {wanted:?}"
                    );
                }
            }
        }
        // Twice the size, every texel is four pixels.
        let double = host.item_pixels(&stack("minecraft:diamond"), 32).unwrap();
        for at in 0..1024 {
            let small = at / 64 * 16 + at % 32 / 2;
            assert_eq!(texel(&double, at), texel(&diamond, small), "{at}");
        }
        let stone = host.item_pixels(&stack("minecraft:stone"), 32).unwrap();
        assert_eq!(texel(&stone, 0)[3], 0, "the corner");
        // `Lighting.Entry.ITEMS_3D`: the top is lighter than the right side.
        let light = |x: usize, y: usize| u32::from(texel(&stone, y * 32 + x)[0]);
        let side = |x: usize| (18..22).map(|y| light(x, y)).sum::<u32>();
        assert_eq!(texel(&stone, 16 * 32 + 16)[3], 255);
        assert!((14..18).map(|x| light(x, 7)).sum::<u32>() > side(24));
        for size in [0, 257] {
            assert_eq!(host.item_pixels(&stack("minecraft:stone"), size), None);
        }
    });
}

/// A downloaded skin answers its own image; a bundled one the atlas's texels, which are the
/// resource pack's file. An unknown sprite has none.
#[test]
#[ignore = "daily"]
fn a_mod_reads_a_skins_pixels() {
    with_layers(|game, _| {
        let image: Vec<u8> = (0..64 * 64 * 4).map(|i| (i % 251) as u8).collect();
        game.skin_downloads
            .borrow_mut()
            .remember_image("skins/test", &image);
        assert_eq!(game.skin_pixels("skins/test"), Some((image, [64, 64])));
        assert_eq!(game.skin_pixels("skins/none"), None);
        let (pixels, size) = game.skin_pixels(STEVE).unwrap();
        assert_eq!(size, [64, 64]);
        let root = std::env::var("HORIZON_TEST_RESOURCES").unwrap();
        let file = format!("{root}/assets/minecraft/textures/{STEVE}.png");
        let bytes = std::fs::read(file).unwrap();
        let (_, _, wanted) = horizon_client::hud::decode_bytes(&bytes).unwrap();
        assert!(pixels == wanted, "steve's own pixels");

        let stack =
            |id| mod_api::ItemStack::new(mod_api::__private::item_key(id).unwrap(), 1).unwrap();
        let head = stack("minecraft:player_head");
        let host: &dyn ClientRenderClientHost = &*game;
        assert_eq!(host.head_item_skin(&head).as_deref(), Some(STEVE));
        let stone = stack("minecraft:stone");
        assert_eq!(host.head_item_skin(&stone), None);
    });
}
