//! `render_entity_models` on an end crystal: its parts one by one, and submits pushed after it.
use super::*;
use mod_api::{Hooks, ModelRenderType, ModelSubmit, RenderEntityModelsEvent};
use std::sync::{Arc, Mutex};

type Edit = fn(&mut Vec<ModelSubmit>);
struct Glow(Arc<Mutex<Edit>>);
#[mod_api::__subscriptions]
impl Hooks for Glow {
    fn render_entity_models(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut RenderEntityModelsEvent<'_>,
    ) {
        if event.kind == "minecraft:end_crystal" {
            (self.0.lock().unwrap())(event.models);
        }
    }
}

/// Vertices a cube draws: 6 faces of 4. `EndCrystalModel` has one cube a part: base, outer
/// glass, inner glass and core.
const CUBE: usize = 24;

#[test]
#[ignore = "daily"]
fn a_mod_hides_and_fades_the_crystals_parts_and_adds_a_glow() {
    let edit: Arc<Mutex<Edit>> = Arc::new(Mutex::new(|_| {}));
    let mods = vec![mod_api::ModEntry::new("glow", Box::new(Glow(edit.clone())))].into();
    mod_platform::testing::with_mods(mods, || {
        crate::game::native_entity_refs::tests::with_client_game(|game| {
            game.crystals.push(crate::game::dragon::Crystal {
                attachment_lifetime: Default::default(),
                join: Default::default(),
                id: 9,
                position: Vec3::new(0.5, 64.0, 0.5),
                show_bottom: true,
                time: 0,
                beam: None,
                invulnerable: false,
                fall: (false, 0.0),
                motion: Vec3::ZERO,
                rotation: [0.0; 2],
            });
            let draw = |with: Edit| {
                *edit.lock().unwrap() = with;
                let mut out = Vec::new();
                game.end_crystal_geometry(glam::DVec3::new(0.5, 64.0, -4.0), &mut out);
                out
            };
            let alpha = |v: &Vertex| v.color >> 24;
            let vanilla = draw(|_| {});
            assert_eq!(vanilla.len(), 4 * CUBE);

            let bare = draw(|models| {
                let names: Vec<_> = models[0].parts.iter().map(|p| p.name.as_str()).collect();
                assert_eq!(names, ["base", "outer_glass", "inner_glass", "cube"]);
                assert!(models[0].parts.iter().all(|p| p.visible));
                models[0].parts[0].visible = false;
            });
            assert_eq!(bare.len(), 3 * CUBE, "no base");

            // The core at 23 % (0x3B), the glass gone though the core hangs from it.
            let core = draw(|models| {
                models[0].render_type = ModelRenderType::Translucent;
                for part in &mut models[0].parts {
                    part.visible = part.name == "cube";
                    part.color = 0x3BFF_FFFF;
                }
            });
            assert_eq!(core.len(), CUBE);
            assert!(core.iter().all(|v| alpha(v) == 0x3B));
            let at = |vs: &[Vertex]| vs.iter().map(|v| v.pos).collect::<Vec<_>>();
            assert!(
                at(&core).iter().all(|p| at(&vanilla).contains(p)),
                "where vanilla has it"
            );

            // A second pass over the core, over the untouched crystal.
            let glow = draw(|models| {
                let mut glow = models[0].clone();
                glow.render_type = ModelRenderType::Eyes;
                glow.color = 0xFFF6_12FF;
                glow.parts.retain(|p| p.name == "cube");
                models.push(glow);
            });
            assert_eq!(glow.len(), 5 * CUBE);
            assert_eq!(at(&glow[..4 * CUBE]), at(&vanilla));
            assert!(glow[4 * CUBE..].iter().all(|v| v.normal == [0; 4]), "unlit");
        });
    });
}
