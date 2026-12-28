use super::*;

impl Game<'_> {
    /// Asks the mods to move a mob's whole model this frame (`transform`, row-major 3x4, the
    /// identity on entry).
    pub(in crate::game) fn native_mob_model_transform(
        &self,
        call: mod_api::__private::MobModelTransformCall<'_>,
    ) {
        self.fire_mob_model_transform(call);
    }
}

#[cfg(test)]
mod tests {
    use horizon_client::mobs::{Mob, render::base_transform_at};
    use horizon_core::geometry::Vec3;

    /// Lowers every horse by a quarter of a block and spoils every cow's matrix.
    struct Lower;
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Lower {
        fn mob_model_transform(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::MobModelTransformEvent<'_>,
        ) {
            match event.mob.kind {
                "minecraft:horse" => event.transform[7] += 0.25,
                "minecraft:cow" => event.transform[0] = f32::NAN,
                _ => {}
            }
        }
    }

    /// The matrix every model of the mob starts from moves, down being +y in the model's space.
    #[test]
    #[ignore = "daily"]
    fn a_mod_lowers_a_mobs_whole_model() {
        let mods = vec![mod_api::ModEntry::new("lower", Box::new(Lower))].into();
        mod_platform::testing::with_mods(mods, || {
            crate::game::native_entity_refs::tests::with_client_game(|game| {
                for (id, kind) in [(1, "horse"), (2, "cow"), (3, "pig")] {
                    let kind = game.res.mob_types()[&format!("minecraft:{kind}")].clone();
                    let mob = Mob::new(id, kind, Vec3::ZERO, 0.0);
                    let at = || {
                        base_transform_at(&mob, 1.0, glam::Mat4::IDENTITY)
                            .transform_point3(glam::Vec3::ZERO)
                    };
                    let before = at();
                    let scope = game.mod_mob_model_transform(&mob, 1.0);
                    assert_eq!(scope.is_some(), id == 1);
                    let moved = at() - before;
                    let want = if id == 1 { -0.25 } else { 0.0 };
                    assert!((moved.y - want).abs() < 1e-5, "{moved}");
                    drop(scope);
                    assert_eq!(at(), before);
                }
            });
        });
    }
}
