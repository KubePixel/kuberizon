use super::*;
use horizon_client::clouds::Shape;

impl Game<'_> {
    /// The mods' shape for the clouds' cells.
    pub(in crate::game) fn native_cloud_shape(&self, call: mod_api::__private::CloudShapeCall<'_>) {
        self.fire_cloud_shape(call);
    }
    /// [`Self::native_cloud_shape`] for this frame, vanilla's for one that cannot be drawn.
    pub(in crate::game) fn cloud_shape_now(&self) -> Shape {
        let mut shape = Shape::default();
        if !mod_api::__private::listened(mod_api::HookId::CloudShape) {
            return shape;
        }
        self.native_cloud_shape(mod_api::__private::CloudShapeCall {
            size: &mut shape.size,
            shades: &mut shape.shades,
            alphas: &mut shape.alphas,
        });
        let Shape {
            size,
            shades,
            alphas,
        } = shape;
        let finite = size
            .iter()
            .chain(&shades)
            .chain(&alphas)
            .all(|v| v.is_finite());
        if finite && size.iter().all(|v| *v > 0.0) {
            shape
        } else {
            Shape::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::native_entity_refs::tests::with_client_game;

    /// Thick clouds that fade upwards, `self.0` blocks high.
    struct Thick(f32);
    #[mod_api::__subscriptions]
    impl mod_api::Hooks for Thick {
        fn cloud_shape(
            &self,
            _: &dyn mod_api::ClientHost,
            event: &mut mod_api::CloudShapeEvent<'_>,
        ) {
            event.size[1] = self.0;
            event.alphas[1] = 0.05;
        }
    }

    #[test]
    #[ignore = "daily"]
    fn a_mod_shapes_the_clouds() {
        with_client_game(|game| {
            assert_eq!(game.cloud_shape_now(), Shape::default());
            let thick = Shape {
                size: [12.0; 3],
                alphas: [1.0, 0.05],
                ..Shape::default()
            };
            for (height, shape) in [
                (12.0, thick),
                (0.0, Shape::default()),
                (f32::NAN, Shape::default()),
            ] {
                let mods = vec![mod_api::ModEntry::new("thick", Box::new(Thick(height)))];
                mod_platform::testing::with_mods(mods.into(), || {
                    assert_eq!(game.cloud_shape_now(), shape);
                });
            }
        });
    }
}
