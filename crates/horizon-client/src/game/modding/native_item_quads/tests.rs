use super::*;
use crate::game::host::draw::GameBlockEntityDrawContext;
use crate::game::native_client_session::tests::logged_client;
use crate::game::native_entity_refs::tests::with_client_game;
use horizon_client::{mesher::Vertex, motion::PlayerMotion};
use horizon_core::geometry::Vec3 as Position;
use horizon_protocol::packets::play::{self, Clientbound as C};
use mod_api::{BlockEntityDrawContext, EntityRef, LivingRef};

const DISPLAY: mod_api::ItemDisplayContext = mod_api::ItemDisplayContext::ThirdPersonRightHand;

fn drawn(
    game: &Game<'_>,
    act: impl FnOnce(&mut dyn BlockEntityDrawContext) -> bool,
) -> Vec<Vertex> {
    let lights = diffuse_lights(false);
    let mut draw =
        BlockEntityDraw::posed(1.0, 0, 0xF0F0, [0; 3], Mat4::IDENTITY, lights, Vec::new());
    let answered = act(&mut GameBlockEntityDrawContext::new(game, &mut draw));
    let out = draw.into_vertices();
    assert_eq!(answered, !out.is_empty());
    out
}
/// The atlas sprite every quad of `verts` shows, among `names`.
fn shown<'a>(game: &Game<'_>, verts: &[Vertex], names: &[&'a str]) -> Option<&'a str> {
    names.iter().copied().find(|name| {
        let r = *game.gui.atlas.sprites.get(*name).expect(name);
        !verts.is_empty() && verts.iter().all(|v| holds(r, v.uv))
    })
}
fn api(game: &Game<'_>, stack: &ItemStack) -> mod_api::ItemStack {
    use crate::game::api_values::TryIntoApi;
    let _ = game;
    stack.try_into_api().unwrap()
}

/// `items/bow.json`: `use_duration` over 20 is `bow_pulling_0` under 0.65, `_1` under 0.9 and
/// `_2` from there; `items/crossbow.json` asks `crossbow/pull` (25 ticks) and
/// `items/fishing_rod.json` `fishing_rod/cast`.
#[test]
#[ignore = "daily"]
fn an_item_drawn_for_its_holder_looks_as_it_is_used() {
    with_client_game(|game| {
        let _server = logged_client(game);
        let feet = Position::new(0.5, 64.0, 0.5);
        game.player = Some(PlayerMotion::new(game.motion, feet).unwrap());
        let bows = [
            "item/bow",
            "item/bow_pulling_0",
            "item/bow_pulling_1",
            "item/bow_pulling_2",
        ];
        let bow = ItemStack::new("minecraft:bow", 1);
        game.inventory[game.selected] = Some(bow.clone());
        let epoch = game.native_lifecycle.epoch().unwrap();
        let player = LivingRef::new(EntityRef::new(epoch, game.own_entity_id() as u32));
        let look =
            |game: &Game<'_>, stack: &ItemStack, holder: ItemHolder, names: &[&'static str]| {
                let stack = api(game, stack);
                let verts = drawn(game, |draw| draw.item_held(&stack, DISPLAY, holder));
                shown(game, &verts, names)
            };
        let main = ItemHolder::new(player, Hand::Main);
        assert_eq!(look(game, &bow, main, &bows), Some("item/bow"));
        game.use_duration = 72_000;
        for (ticks, name) in [
            (1, bows[1]),
            (13, bows[2]),
            (17, bows[2]),
            (18, bows[3]),
            (20, bows[3]),
        ] {
            game.using = Some((game.selected, ticks));
            assert_eq!(look(game, &bow, main, &bows), Some(name), "{ticks}");
        }
        // The other hand holds an equal bow, at rest; the mod's own ticks win over the player's.
        let off = ItemHolder::new(player, Hand::Off);
        assert_eq!(look(game, &bow, off, &bows), Some("item/bow"));
        assert_eq!(look(game, &bow, main.ticks_using(1), &bows), Some(bows[1]));
        game.using = None;
        assert_eq!(look(game, &bow, main.ticks_using(20), &bows), Some(bows[3]));
        let crossbow = ItemStack::new("minecraft:crossbow", 1);
        let crossbows = [
            "item/crossbow_standby",
            "item/crossbow_pulling_0",
            "item/crossbow_pulling_2",
        ];
        for (ticks, name) in [(1, crossbows[1]), (25, crossbows[2])] {
            let holder = main.ticks_using(ticks);
            assert_eq!(
                look(game, &crossbow, holder, &crossbows),
                Some(name),
                "{ticks}"
            );
        }

        // A mob holds it: `updateForLiving` reads any entity.
        let types = &game.remote.as_ref().unwrap().builtin;
        let types = types.get("minecraft:entity_type").unwrap();
        let kind = types.id("minecraft:skeleton").unwrap();
        game.handle_packet(C::AddEntity(play::AddEntity {
            id: 44,
            uuid: 44,
            kind,
            position: [0.5, 64.0, 0.5],
            velocity: [0.0; 3],
            pitch: 0,
            yaw: 0,
            head_yaw: 0,
            data: 0,
        }))
        .unwrap();
        let skeleton = game.mobs.iter_mut().find(|m| m.id == 44).unwrap();
        skeleton.extra.using_item = 20;
        let mob = |id| ItemHolder::new(LivingRef::new(EntityRef::new(epoch, id)), Hand::Main);
        assert_eq!(look(game, &bow, mob(44), &bows), Some(bows[3]));
        // No such holder: nothing drawn, and said so.
        assert_eq!(look(game, &bow, mob(45), &bows), None);
    });
}

/// Quads read, moved one by one and drawn again are the item's own but for what moved.
#[test]
#[ignore = "daily"]
fn an_items_quads_are_read_moved_and_drawn_one_by_one() {
    with_client_game(|game| {
        for id in [
            "minecraft:water_bucket",
            "minecraft:grass_block",
            "minecraft:shield",
            "minecraft:slime_block",
        ] {
            let mut stack = ItemStack::new(id, 1);
            stack.enchant("minecraft:unbreaking", 1);
            let stack = api(game, &stack);
            let whole = drawn(game, |draw| draw.item(&stack, DISPLAY, None, 0));
            let mut quads = Vec::new();
            let again = drawn(game, |draw| {
                quads = draw.item_quads(&stack, DISPLAY, None);
                quads.iter().all(|quad| draw.item_quad(quad))
            });
            assert_eq!(again.len(), whole.len(), "{id}");
            // Out of its layer's transform a corner is in the model's own cube; a flat item is a
            // sixteenth thick about its middle (`ItemModelGenerator`: z 7.5 to 8.5).
            for quad in quads.iter().filter(|_| id != "minecraft:shield") {
                assert_eq!(quad.layer, 0, "{id}");
                let back = Mat4::from_cols_array_2d(&quad.transform).inverse();
                for corner in quad.corners {
                    let at = back.transform_point3(Vec3::from_array(corner)) * 16.0;
                    let thick = match id {
                        "minecraft:water_bucket" => 7.5..=8.5,
                        _ => 0.0..=16.0,
                    };
                    let near = |v: f32, [lo, hi]: [f32; 2]| (lo - 1e-3..=hi + 1e-3).contains(&v);
                    assert!(
                        near(at.x, [0.0, 16.0]) && near(at.y, [0.0, 16.0]),
                        "{id} {at}"
                    );
                    assert!(near(at.z, [*thick.start(), *thick.end()]), "{id} {at}");
                }
            }
            for (a, b) in again.iter().zip(&whole) {
                let close =
                    |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4);
                assert!(
                    close(&a.pos, &b.pos) && close(&a.uv, &b.uv),
                    "{id} {a:?} {b:?}"
                );
                assert_eq!((a.layer, a.light), (b.layer, b.light), "{id}");
                let shade = |c: u32| c.to_le_bytes();
                let off = (0..4)
                    .map(|i| shade(a.color)[i].abs_diff(shade(b.color)[i]))
                    .max();
                assert!(off <= Some(2), "{id} {:08x} {:08x}", a.color, b.color);
            }
            if id == "minecraft:water_bucket" {
                assert!(
                    quads
                        .iter()
                        .all(|q| q.sprite == "item/water_bucket" && q.glint)
                );
                assert!(
                    quads
                        .iter()
                        .flat_map(|q| q.uv)
                        .flatten()
                        .all(|t| (-0.01..=16.01).contains(&t))
                );
                // One quad lifted, the rest where they were.
                for corner in &mut quads[0].corners {
                    corner[1] += 0.5;
                }
                let moved = drawn(game, |draw| quads.iter().all(|quad| draw.item_quad(quad)));
                for (i, (a, b)) in moved.iter().zip(&whole).enumerate() {
                    let up = if i < 4 { 0.5 } else { 0.0 };
                    assert!((a.pos[1] - b.pos[1] - up).abs() < 1e-4, "{i}");
                }
            }
        }
        let air = api(game, &ItemStack::new("minecraft:air", 1));
        drawn(game, |draw| {
            assert_eq!(draw.item_quads(&air, DISPLAY, None), []);
            false
        });
    });
}

/// A quad finds any texture of the packs, an item's and a particle's too, by either name, and a
/// blended one keeps its colour, alpha and light.
#[test]
#[ignore = "daily"]
fn a_quad_takes_any_texture_and_its_blend() {
    with_client_game(|game| {
        let corners = [[0., 1., 0.], [0., 0., 0.], [1., 0., 0.], [1., 1., 0.]];
        let uv = [0.0, 0.0, 16.0, 16.0];
        for name in [
            "item/apple",
            "minecraft:item/apple",
            "particle/flame",
            "minecraft:block/stone",
        ] {
            let quad = drawn(game, |draw| draw.quad(name, corners, uv, 0xFF_FFFF));
            let bare = name.trim_start_matches("minecraft:");
            assert_eq!(shown(game, &quad, &[bare]), Some(bare), "{name}");
        }
        for (blend, depth, layer) in [
            (SpriteBlend::Alpha, true, gfx::SPRITE_ALPHA_OVERLAY),
            (SpriteBlend::Additive, true, gfx::SPRITE_ADDITIVE_OVERLAY),
            (SpriteBlend::Alpha, false, gfx::SPRITE_ALPHA_ON_TOP_OVERLAY),
            (
                SpriteBlend::Additive,
                false,
                gfx::SPRITE_ADDITIVE_ON_TOP_OVERLAY,
            ),
        ] {
            let quad = drawn(game, |draw| {
                draw.sprite_quad(
                    "minecraft:particle/flame",
                    corners,
                    uv,
                    0x3CFF_A050,
                    blend,
                    depth,
                )
            });
            assert_eq!(
                shown(game, &quad, &["particle/flame"]),
                Some("particle/flame")
            );
            assert!(quad.iter().all(|v| v.layer == layer && v.light == 0xF0F0));
            // ABGR, unshaded.
            assert!(quad.iter().all(|v| v.color == 0x3C50_A0FF));
        }
        let none = |name: &str| {
            drawn(game, |draw| {
                draw.sprite_quad(name, corners, uv, u32::MAX, SpriteBlend::Alpha, true)
            })
        };
        assert_eq!(none("particle/no_such").len(), 0);
    });
}
