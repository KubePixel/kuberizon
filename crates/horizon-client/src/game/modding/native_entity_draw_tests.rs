//! `entity_draw`: a mod poses, moves, hides and redraws any vanilla entity before it is drawn,
//! and `particle_created` names the arrow a critical trail is from.
use super::Game;
use horizon_client::{
    arrows::{ArrowEvent, ArrowParticle, ArrowState},
    items::ItemStack,
    mesher::Vertex,
    mobs::Mob,
    projectiles::{Projectile, ProjectileKind},
};
use horizon_core::{geometry::Vec3, position::BlockPos};
use mod_api::{EntityDrawEvent, Flow, Hooks, ParticleCreatedEvent};
use std::sync::{Arc, Mutex};

const ID: u32 = 4321;
const AT: Vec3 = Vec3::new(0.5, 64.0, 0.5);
const CAMERA: glam::DVec3 = glam::DVec3::new(0.5, 64.5, -4.5);

/// What the mod answers about entity [`ID`], and what it was told.
#[derive(Default)]
struct Wish {
    /// Turn it a quarter about its feet: x' = z, z' = -x.
    turn: bool,
    offset: [f32; 3],
    hidden: bool,
    /// Draw a quad of its own a block above the feet.
    quad: bool,
    /// The kind of thing stuck in a body to leave out.
    unstuck: &'static str,
    /// What was asked of things stuck in bodies: kind, index, direction.
    stuck: Vec<(String, u32, [f32; 3])>,
    asked: Vec<Asked>,
    /// The yaw and pitch of each.
    turned: Vec<[f32; 2]>,
    sources: Vec<(String, String, Option<i32>)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Asked {
    kind: String,
    position: [f64; 3],
    velocity: [f64; 3],
    in_ground: bool,
    shake: f32,
    stack: Option<String>,
    block: bool,
}

struct Poser(Arc<Mutex<Wish>>);

#[mod_api::__subscriptions]
impl Hooks for Poser {
    fn entity_draw(&self, host: &dyn mod_api::ClientHost, event: &mut EntityDrawEvent<'_>) {
        if event.entity != ID {
            return;
        }
        let mut wish = self.0.lock().unwrap();
        wish.turned.push(event.rotation);
        wish.asked.push(Asked {
            kind: event.kind.to_owned(),
            position: event.position,
            velocity: event.velocity,
            in_ground: event.in_ground,
            shake: event.shake,
            stack: event.stack.map(|s| s.item().id(host)),
            block: event.state.is_some(),
        });
        if wish.turn {
            *event.pose = [0., 0., 1., 0., 0., 1., 0., 0., -1., 0., 0., 0.];
        }
        *event.offset = wish.offset;
        event.hidden = wish.hidden;
        if wish.quad {
            let corners = [
                [0.0, 2.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
                [1.0, 2.0, 0.0],
            ];
            event
                .draw
                .quad("block/stone", corners, [0.0, 0.0, 16.0, 16.0], 0xFF_FFFF);
        }
    }
    fn stuck_in_body_item(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::StuckInBodyItemEvent<'_>,
    ) {
        let mut wish = self.0.lock().unwrap();
        let asked = (event.kind.to_owned(), event.index, event.direction);
        wish.stuck.push(asked);
        event.hidden = event.kind == wish.unstuck;
        if event.hidden {
            let at = [[0.0; 3]; 4];
            event
                .draw
                .quad("block/stone", at, [0.0, 0.0, 16.0, 16.0], 0xFF_FFFF);
        }
    }
    fn particle_created(&self, event: &mut ParticleCreatedEvent<'_>) -> Flow {
        self.0.lock().unwrap().sources.push((
            event.particle.to_string(),
            event.source.to_string(),
            event.source_entity,
        ));
        Flow::Continue
    }
}

fn with_poser(check: impl FnOnce(&mut Game<'_>, &Mutex<Wish>)) {
    let wish: Arc<Mutex<Wish>> = Arc::default();
    let mods = vec![mod_api::ModEntry::new(
        "poser",
        Box::new(Poser(wish.clone())),
    )]
    .into();
    mod_platform::testing::with_mods(mods, || {
        super::native_entity_refs::tests::with_client_game(|game| {
            game.mobs.clear();
            check(game, &wish);
        });
    });
}

/// Everything the level's entities draw in one frame, at partial tick 1.
fn frame(game: &mut Game<'_>) -> Vec<Vertex> {
    let mut out = game.entity_geometry(CAMERA, 1.0, None, &[], Vec::new()).0;
    game.end_geometry(CAMERA, &mut out);
    out
}

fn arrow() -> Projectile {
    let kind = ProjectileKind::Arrow {
        critical: true,
        base_damage: 2.0,
        effect: None,
    };
    let mut arrow = Projectile::new(kind, AT, None);
    arrow.id = ID;
    arrow.velocity = Vec3::new(0.0, -0.25, 1.5);
    arrow.arrow = Some(Box::new(ArrowState::new()));
    arrow
}

/// Puts one entity of `kind`, id [`ID`], at [`AT`], alone in the level.
fn only(game: &mut Game<'_>, kind: &str) {
    game.mobs.clear();
    game.creatures.projectiles.clear();
    game.tnts.clear();
    game.crystals.clear();
    game.boats.clear();
    game.carts.clear();
    game.falling.clear();
    match kind {
        "minecraft:zombie" => {
            let zombie = game.res.mob_types().get(kind).unwrap().clone();
            game.mobs.push(Mob::new(ID, zombie, AT, 0.0));
        }
        "minecraft:arrow" => game.creatures.projectiles.push(arrow()),
        "minecraft:spectral_arrow" => {
            let mut arrow = arrow();
            arrow.arrow.as_mut().unwrap().spectral = true;
            game.creatures.projectiles.push(arrow);
        }
        "minecraft:snowball" => {
            let mut ball = Projectile::new(ProjectileKind::Snowball, AT, None);
            ball.id = ID;
            game.creatures.projectiles.push(ball);
        }
        "minecraft:tnt" => {
            game.add_primed_tnt(BlockPos::new(0, 64, 0), 0.0, 80, None, None);
            let tnt = game.tnts.last_mut().unwrap();
            (tnt.id, tnt.position, tnt.previous) = (ID, AT, AT);
        }
        "minecraft:end_crystal" => game.crystals.push(crate::game::dragon::Crystal {
            attachment_lifetime: Default::default(),
            join: Default::default(),
            id: ID,
            position: AT,
            show_bottom: true,
            time: 0,
            beam: None,
            invulnerable: false,
            fall: (false, 0.0),
            motion: Vec3::ZERO,
            rotation: [0.0; 2],
        }),
        "minecraft:oak_boat" => {
            let mut boat = crate::game::boats::Boat::new(ID, "oak".into(), AT, 0.0);
            boat.previous = AT;
            game.boats.push(boat);
        }
        "minecraft:chest_minecart" => {
            let kind = crate::game::minecarts::CartKind::Chest;
            let mut cart = crate::game::minecarts::Minecart::new(ID, kind, AT);
            cart.previous = AT;
            game.carts.push(cart);
        }
        "minecraft:falling_block" => {
            let sand = game.pack.assets.registry.default_state("minecraft:sand");
            game.falling.push(crate::game::FallingBlock {
                on_ground: false,
                attachment_lifetime: Default::default(),
                rotation: [0.0; 2],
                join: Default::default(),
                id: ID,
                state: sand.unwrap(),
                start_pos: BlockPos::new(0, 70, 0),
                position: AT,
                previous: AT,
                velocity: Vec3::ZERO,
                age: 0,
                no_gravity: false,
                portal: Default::default(),
                drop_item: true,
                fall_distance: 0.0,
                stuck: Vec3::ZERO,
                damage: Default::default(),
                saved: None,
            });
        }
        _ => unreachable!("{kind}"),
    }
}

/// Every kind's draw turns about its feet and moves as the mod asked, goes when hidden, and
/// stays vanilla's, byte for byte, when the mod answers nothing.
#[test]
#[ignore = "daily"]
fn a_mod_turns_moves_and_hides_any_vanilla_entitys_draw() {
    with_poser(|game, wish| {
        for kind in [
            "minecraft:zombie",
            "minecraft:arrow",
            "minecraft:spectral_arrow",
            "minecraft:snowball",
            "minecraft:tnt",
            "minecraft:end_crystal",
            "minecraft:oak_boat",
            "minecraft:chest_minecart",
            "minecraft:falling_block",
        ] {
            only(game, kind);
            *wish.lock().unwrap() = Wish::default();
            let vanilla = frame(game);
            assert!(!vanilla.is_empty(), "{kind} draws");
            let asked = std::mem::take(&mut wish.lock().unwrap().asked);
            assert_eq!(asked.len(), 1, "{kind} is asked about once a frame");
            assert_eq!(asked[0].kind, kind);
            assert_eq!(asked[0].position, [0.5, 64.0, 0.5], "{kind}");
            assert_eq!(
                asked[0].block,
                kind == "minecraft:falling_block" || kind == "minecraft:tnt"
            );

            {
                let mut wish = wish.lock().unwrap();
                (wish.turn, wish.offset) = (true, [0.0, 1.0, 0.0]);
            }
            let moved = frame(game);
            assert_eq!(moved.len(), vanilla.len(), "{kind}");
            for (moved, vanilla) in moved.iter().zip(&vanilla) {
                // From the camera to the feet: (0, -0.5, 5).
                let [x, y, z] = [vanilla.pos[0], vanilla.pos[1] + 0.5, vanilla.pos[2] - 5.0];
                let wanted = [z, y + 1.0 - 0.5, -x + 5.0];
                for (a, b) in moved.pos.iter().zip(wanted) {
                    assert!((a - b).abs() < 1e-3, "{kind}: {:?} {wanted:?}", moved.pos);
                }
                assert_eq!(
                    (moved.uv, moved.color),
                    (vanilla.uv, vanilla.color),
                    "{kind}"
                );
            }

            *wish.lock().unwrap() = Wish {
                hidden: true,
                ..Wish::default()
            };
            assert_eq!(frame(game).len(), 0, "{kind} hidden");
            // A mod's own sprite in its place: one quad, a block over the feet.
            wish.lock().unwrap().quad = true;
            let own = frame(game);
            assert_eq!(own.len(), 4, "{kind}");
            assert_eq!(own[1].pos, [0.0, 0.5, 5.0], "{kind}");
        }
    });
}

/// An item frame with what is in it, and a block display, turn about where they are, move and hide.
#[test]
#[ignore = "daily"]
fn a_mod_turns_moves_and_hides_frames_and_displays() {
    with_poser(|game, wish| {
        game.item_frames.push(horizon_client::entities::ItemFrame {
            id: ID,
            pos: [0, 64, 0],
            facing: 3,
            glow: false,
            item: Some(ItemStack::new("minecraft:stone", 1)),
            rotation: 0,
            drop_chance: 1.0,
            fixed: false,
            invisible: false,
            check_interval: 0,
            attachment_lifetime: Default::default(),
            join: Default::default(),
            custom_name: None,
            random: horizon_core::random::EntityRandom::own(
                horizon_core::random::LegacyRandom::new(0),
            ),
        });
        use crate::game::text_displays::{RemoteTextDisplay, Shows};
        let mut display = RemoteTextDisplay::new(Shows::Block, [0.5, 64.0, 0.5], 0.0);
        let stone = game.pack.assets.registry.default_state("minecraft:stone");
        let stone = horizon_protocol::entity_data::Value::Id(stone.unwrap().0 as i32);
        display.show(&[(23, 0, stone)], None);
        game.text_displays.insert(ID as i32, display);
        let draw = |game: &mut Game<'_>, frame: bool| {
            let mut out = Vec::new();
            match frame {
                true => game.frame_geometry(CAMERA, &mut out),
                false => game.block_item_display_geometry(CAMERA, 1.0, &mut out),
            }
            out
        };
        for (frame, kind, at) in [
            // On the north block's south face: `BlockAttachedEntity`'s 0.46875 behind the centre.
            (true, "minecraft:item_frame", [0.5, 64.5, 0.03125]),
            (false, "minecraft:block_display", [0.5, 64.0, 0.5]),
        ] {
            *wish.lock().unwrap() = Wish::default();
            let vanilla = draw(game, frame);
            assert!(!vanilla.is_empty(), "{kind} draws");
            let asked = std::mem::take(&mut wish.lock().unwrap().asked);
            assert_eq!((asked.len(), asked[0].kind.as_str()), (1, kind));
            assert_eq!(asked[0].position, at);
            assert_eq!(asked[0].stack.is_some(), frame);
            {
                let mut wish = wish.lock().unwrap();
                (wish.turn, wish.offset) = (true, [0.0, 1.0, 0.0]);
            }
            let moved = draw(game, frame);
            assert_eq!(moved.len(), vanilla.len(), "{kind}");
            let pivot = (glam::DVec3::from(at) - CAMERA).as_vec3();
            for (moved, vanilla) in moved.iter().zip(&vanilla) {
                let v = glam::Vec3::from(vanilla.pos) - pivot;
                let wanted = pivot + glam::Vec3::new(v.z, v.y + 1.0, -v.x);
                let off = (glam::Vec3::from(moved.pos) - wanted).length();
                assert!(off < 1e-3, "{kind}: {:?} {wanted}", moved.pos);
            }
            *wish.lock().unwrap() = Wish {
                hidden: true,
                ..Wish::default()
            };
            assert!(draw(game, frame).is_empty(), "{kind} hidden");
        }
    });
}

/// `AbstractArrow.isInGround`, `ArrowRenderState.shake` (`shakeTime - partialTick`), its pickup
/// stack and motion, and `ItemSupplier.getItem` of a thrown item.
#[test]
#[ignore = "daily"]
fn a_mod_is_told_an_arrow_is_stuck_and_what_a_thrown_item_shows() {
    with_poser(|game, wish| {
        only(game, "minecraft:arrow");
        frame(game);
        game.creatures.projectiles.update(0, |arrow| {
            let state = arrow.arrow.as_mut().unwrap();
            (state.in_ground, state.shake) = (true, 7);
            state.pickup_item = ItemStack::new("minecraft:tipped_arrow", 1);
        });
        frame(game);
        only(game, "minecraft:snowball");
        frame(game);
        let asked = std::mem::take(&mut wish.lock().unwrap().asked);
        assert_eq!((asked[0].in_ground, asked[0].shake), (false, -1.0));
        assert_eq!(asked[0].stack.as_deref(), Some("minecraft:arrow"));
        assert_eq!(asked[0].velocity, [0.0, -0.25, 1.5]);
        assert_eq!((asked[1].in_ground, asked[1].shake), (true, 6.0));
        assert_eq!(asked[1].stack.as_deref(), Some("minecraft:tipped_arrow"));
        assert_eq!(asked[2].stack.as_deref(), Some("minecraft:snowball"));
    });
}

/// `ThrowableProjectile.tick` turns a thrown potion a fifth of the way to its motion
/// (`Projectile.updateRotation`), from the way it was shot; it draws half way between two ticks.
#[test]
#[ignore = "daily"]
fn a_mod_is_told_which_way_a_thrown_potion_points() {
    with_poser(|game, wish| {
        let shot = Vec3::new(0.3, 0.4, 0.0);
        game.potions
            .add_remote_thrown(ID, "minecraft:splash_potion", AT, shot);
        game.step_remote_thrown();
        game.thrown_potion_geometry(CAMERA, 0.5, &mut Vec::new());
        let turned = std::mem::take(&mut wish.lock().unwrap().turned);
        // Shot at atan2(0.4, 0.3), then (0.3, 0.4 - 0.05) * 0.99: atan2(0.3465, 0.297).
        let (before, target) = (53.1301_f32, 49.3987);
        let after = before + 0.2 * (target - before);
        assert_eq!(turned.len(), 1);
        let [yaw, pitch] = turned[0];
        assert!((yaw - 90.0).abs() < 0.01, "{yaw}");
        assert!((pitch - (before + after) / 2.0).abs() < 0.01, "{pitch}");
    });
}

/// A moved mob's name tag and shadow follow `offset`; `pose` leaves them.
#[test]
#[ignore = "daily"]
fn a_moved_mobs_shadow_goes_with_it() {
    with_poser(|game, wish| {
        only(game, "minecraft:zombie");
        frame(game);
        let vanilla = game.entity_shadow_casters(1.0);
        wish.lock().unwrap().offset = [2.0, 1.0, 0.0];
        frame(game);
        let moved = game.entity_shadow_casters(1.0);
        assert_eq!((vanilla.len(), moved.len()), (1, 1));
        assert_eq!(moved[0].0 - vanilla[0].0, glam::DVec3::new(2.0, 1.0, 0.0));
        wish.lock().unwrap().offset = [0.0; 3];
        frame(game);
        assert_eq!(game.entity_shadow_casters(1.0)[0].0, vanilla[0].0);
    });
}

/// `AbstractArrow.tick`'s crit trail names its arrow; a splash does not.
#[test]
#[ignore = "daily"]
fn an_arrows_crit_particles_name_the_arrow() {
    with_poser(|game, wish| {
        game.particles.camera = [0.5, 64.0, 0.5];
        for kind in [
            ArrowParticle::Crit,
            ArrowParticle::Bubble,
            ArrowParticle::Splash,
        ] {
            game.arrow_event(
                AT,
                ArrowEvent::Particle {
                    arrow: ID,
                    kind,
                    position: AT,
                    velocity: Vec3::ZERO,
                },
            );
        }
        let arrow = |particle: &str| {
            (
                particle.to_owned(),
                "abstract_arrow".to_owned(),
                Some(ID as i32),
            )
        };
        assert_eq!(
            wish.lock().unwrap().sources,
            [
                arrow("minecraft:crit"),
                arrow("minecraft:bubble"),
                ("minecraft:splash".to_owned(), "unknown".to_owned(), None),
            ]
        );
    });
}

/// `StuckInBodyLayer.submit`: each arrow and stinger is asked about where vanilla sticks it, the
/// same place every frame, and a hidden one leaves the mod's own there.
#[test]
#[ignore = "daily"]
fn a_mod_replaces_the_arrows_stuck_in_a_player() {
    with_poser(|game, wish| {
        let player = game.res.player_type().clone().unwrap();
        let mut player = Mob::new(66, player, AT, 0.0);
        (player.extra.stuck.arrows, player.extra.stuck.stingers) = (3, 2);
        let draw = |game: &Game<'_>| {
            let mut out = Vec::new();
            game.stuck_in_body_geometry(&player, 66, CAMERA, 1.0, 0xF0, &mut out);
            out
        };
        let vanilla = draw(game);
        let asked = std::mem::take(&mut wish.lock().unwrap().stuck);
        let order: Vec<_> = asked
            .iter()
            .map(|(kind, i, _)| (kind.as_str(), *i))
            .collect();
        let (arrow, stinger) = ("minecraft:arrow", "minecraft:bee_stinger");
        let wanted = [
            (arrow, 0),
            (arrow, 1),
            (arrow, 2),
            (stinger, 0),
            (stinger, 1),
        ];
        assert_eq!(order, wanted);
        // `-(2 * mid - 1)` of a `mid` in 0..1.
        assert!(
            asked
                .iter()
                .all(|(_, _, d)| d.iter().all(|v| v.abs() <= 1.0))
        );
        let stingers = {
            wish.lock().unwrap().unstuck = arrow;
            draw(game)
        };
        assert_eq!(wish.lock().unwrap().stuck, asked, "the same places again");
        wish.lock().unwrap().unstuck = stinger;
        let arrows = draw(game);
        // Three quads for the arrows, two for the stingers, and the other kind as vanilla's.
        assert_eq!(stingers.len() - 12 + arrows.len() - 8, vanilla.len());
        assert!(stingers.len() > 12 && arrows.len() > 8);
        let at = |vs: &[Vertex]| vs.iter().map(|v| v.pos).collect::<Vec<_>>();
        assert_eq!(at(&stingers[12..]), at(&vanilla[arrows.len() - 8..]));
    });
}
