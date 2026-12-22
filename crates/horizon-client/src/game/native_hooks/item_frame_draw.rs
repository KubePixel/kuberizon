use super::*;

impl Game<'_> {
    /// The model of the item frame `entity_id` is about to be drawn, multiplied by `tint`.
    pub(in crate::game) fn native_item_frame_draw(
        &self,
        entity_id: u32,
        pos: [i32; 3],
        glow: bool,
        map: bool,
        tint: &mut u32,
        canceled: &mut bool,
    ) {
        self.fire_item_frame_draw(entity_id, pos, glow, map, tint, canceled);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::native_entity_refs::tests::with_client_game;
    use horizon_client::entities::ItemFrame;
    use mod_api::{ClientHost, Flow, Hooks, ItemFrameDrawEvent, RenderItemInFrameEvent};

    /// Frame 3 is tinted, 4 is not drawn, and 5's item, seen without its frame, is moved and
    /// scaled.
    struct Frames;
    #[mod_api::__subscriptions]
    impl Hooks for Frames {
        fn item_frame_draw(&self, _: &dyn ClientHost, event: &mut ItemFrameDrawEvent) -> Flow {
            assert_eq!(
                (event.glow, event.map, event.tint),
                (false, false, 0xFF_FFFF)
            );
            event.tint = 0x80_40_20;
            if event.entity_id == 4 {
                return Flow::Cancel;
            }
            assert_eq!((event.entity_id, event.pos), (3, [1, 64, 1]));
            Flow::Continue
        }
        fn render_item_in_frame(
            &self,
            _: &dyn ClientHost,
            event: &mut RenderItemInFrameEvent<'_>,
        ) -> Flow {
            assert_eq!(event.invisible, event.entity_id == 5);
            if event.invisible {
                (*event.offset, event.scale) = ([0.0, 0.0, -0.0625], 2.0);
            }
            Flow::Continue
        }
    }

    fn frame(id: u32, item: bool) -> ItemFrame {
        ItemFrame {
            id,
            pos: [1, 64, 1],
            facing: 1,
            glow: false,
            item: item.then(|| horizon_client::items::ItemStack::new("minecraft:stone", 1)),
            rotation: 0,
            drop_chance: 1.0,
            fixed: false,
            invisible: id == 5,
            check_interval: 0,
            attachment_lifetime: Default::default(),
            join: Default::default(),
            custom_name: None,
            random: horizon_core::random::EntityRandom::own(
                horizon_core::random::LegacyRandom::new(0),
            ),
        }
    }

    #[test]
    #[ignore = "daily"]
    fn a_mod_tints_or_hides_a_frame_and_moves_an_unframed_item() {
        let mods = || vec![mod_api::ModEntry::new("frames", Box::new(Frames))].into();
        with_client_game(|game| {
            let mut draw = |frame: ItemFrame, modded: bool| {
                game.item_frames = Default::default();
                game.item_frames.push(frame);
                let mut out = Vec::new();
                let camera = glam::DVec3::new(1.5, 64.5, 1.5);
                if modded {
                    mod_platform::testing::with_mods(mods(), || {
                        game.frame_geometry(camera, &mut out)
                    });
                } else {
                    game.frame_geometry(camera, &mut out);
                }
                out
            };
            let (plain, tinted) = (draw(frame(3, false), false), draw(frame(3, false), true));
            assert!(!plain.is_empty());
            assert!(plain.iter().all(|v| v.color == 0xFFFF_FFFF));
            assert_eq!(tinted.len(), plain.len());
            assert!(
                tinted
                    .iter()
                    .all(|v| v.color.to_le_bytes() == [0x80, 0x40, 0x20, 0xFF])
            );
            assert!(draw(frame(4, false), true).is_empty());

            let (plain, moved) = (draw(frame(5, true), false), draw(frame(5, true), true));
            assert!(!plain.is_empty());
            assert_eq!(plain.len(), moved.len());
            // Up is out of a frame on the floor. The item's middle is half a block into its cell's
            // floor and comes up 1/16; a corner is twice as far from it.
            for (a, b) in plain.iter().zip(&moved) {
                let ([ax, ay, az], [bx, by, bz]) = (a.pos, b.pos);
                let close = |a: f32, b: f32| (a - b).abs() < 1.0e-4;
                assert!(
                    close(bx, ax * 2.0) && close(bz, az * 2.0),
                    "{:?} {:?}",
                    a.pos,
                    b.pos
                );
                assert!(close(by + 0.5 - 0.0625, (ay + 0.5) * 2.0), "{ay} {by}");
            }
        });
    }
}
