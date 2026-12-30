//! Items a mod draws as something holds them, quad by quad, and its blended sprite quads
//! (`BlockEntityDrawContext::item_held`, `item_quads`, `item_quad` and `sprite_quad`).
use super::{Game, commands::Target, native_block_entity_draw::BlockEntityDraw};
use glam::{Mat4, Vec3};
use horizon_assets::item_model::{DisplayContext, OwnerState};
use horizon_client::{
    block_entity_render::diffuse_lights,
    gfx,
    hud::Rect,
    item_render::{
        Foil, ItemQuad, ItemRenderState, ItemSink, LayerGeometry, WorldSink, sprite_name,
    },
    items::ItemStack,
};
use mod_api::{Hand, ItemHolder, ItemModelQuad, SpriteBlend};

/// The corners of a quad's `uv` rectangle, in `native_draw_quad`'s order.
fn rect_corners([u0, v0, u1, v1]: [f32; 4]) -> [[f32; 2]; 4] {
    [[u0, v0], [u0, v1], [u1, v1], [u1, v0]].map(|uv| uv.map(|t| t / 16.0))
}
fn in_atlas(r: Rect, [u, v]: [f32; 2]) -> [f32; 2] {
    [r.u0 + (r.u1 - r.u0) * u, r.v0 + (r.v1 - r.v0) * v]
}
fn holds(r: Rect, [u, v]: [f32; 2]) -> bool {
    (r.u0..=r.u1).contains(&u) && (r.v0..=r.v1).contains(&v)
}

impl Game<'_> {
    /// `stack` resolved as `holder` holds it (`ItemModelResolver.updateForLiving`), `None` for a
    /// holder this client does not see.
    fn resolve_held_item(
        &self,
        stack: &ItemStack,
        display: DisplayContext,
        holder: ItemHolder,
    ) -> Option<ItemRenderState> {
        let off_hand = holder.hand == Hand::Off;
        let (mut owner, id): (OwnerState, u32) =
            match self.native_entity_read_target(holder.entity.entity())? {
                Target::Player => {
                    let mut owner = self.player_owner(None);
                    // The hand says which stack this is, whatever copy of it the mod draws.
                    owner.fishing_cast_with_this_item =
                        self.cast_rod().is_some() && self.main_hand_rod() != off_hand;
                    owner.is_selected = !off_hand;
                    owner.is_carried = !off_hand;
                    if let Some((_, ticks)) =
                        self.using.filter(|_| self.used_hand() == Some(holder.hand))
                    {
                        owner.using_this_item = true;
                        owner.use_duration = self.drawn_use_duration(stack);
                        owner.use_item_remaining_ticks = self.use_duration - ticks as i32;
                        owner.crossbow_charge_duration = self.held_crossbow_charge(stack);
                    }
                    (owner, self.own_entity_id() as u32)
                }
                Target::Mob(id) => {
                    let mob = self.mobs.seek(|m| m.id == id).filter(|m| !m.removed)?;
                    (self.mob_item_owner(mob, off_hand, false), id)
                }
                _ => return None,
            };
        if let Some(ticks) = holder.ticks_using {
            owner.using_this_item = true;
            owner.use_duration = self.drawn_use_duration(stack);
            owner.use_item_remaining_ticks = owner.use_duration - ticks;
            owner.crossbow_charge_duration = self.held_crossbow_charge(stack);
        }
        let hand = match holder.hand {
            Hand::Main => horizon_client::cit::Hand::Main,
            Hand::Off => horizon_client::cit::Hand::Off,
        };
        let seed = (id as i32).wrapping_add(display as i32);
        Some(self.resolve_item_in_hand(stack, display, Some(&owner), seed, hand))
    }

    /// Draws `stack` as `holder` holds it.
    pub(super) fn native_draw_item_held(
        &self,
        draw: &mut BlockEntityDraw,
        stack: &ItemStack,
        display: DisplayContext,
        holder: ItemHolder,
    ) -> bool {
        let item = self.resolve_held_item(stack, display, holder);
        let Some(item) = item.filter(|item| !item.is_empty()) else {
            return false;
        };
        let (pose, light) = (draw.pose(), draw.light());
        self.submit_item_world(&item, pose, light, draw.vertices_mut());
        true
    }

    /// The quads `stack` would draw with, each with its look.
    pub(super) fn native_draw_item_quads(
        &self,
        stack: &ItemStack,
        display: DisplayContext,
        holder: Option<ItemHolder>,
    ) -> Vec<ItemModelQuad> {
        let state = match holder {
            Some(holder) => self.resolve_held_item(stack, display, holder),
            None => Some(self.resolve_item(stack, display, None, 0)),
        };
        let Some(state) = state else {
            return Vec::new();
        };
        let sprites = &self.gui.atlas.sprites;
        let mut quads: Vec<(u16, [[f32; 4]; 4], ItemQuad)> = Vec::new();
        let renderer = &self.pack.item_renderer;
        for (index, layer) in state.layers.iter().enumerate() {
            let mut of_layer: Vec<ItemQuad> = Vec::new();
            state.submit_layer(
                layer,
                renderer,
                sprites,
                &self.item_host(),
                Mat4::IDENTITY,
                &mut of_layer,
            );
            let transform = layer.matrix.to_cols_array_2d();
            quads.extend(of_layer.into_iter().map(|q| (index as u16, transform, q)));
        }
        // A baked model names its sprites; a special one's are looked for in the atlas, once each.
        let mut known: Vec<(&str, Rect)> = Vec::new();
        for layer in &state.layers {
            if let LayerGeometry::Quads(baked) = &layer.geometry {
                for quad in &baked.quads {
                    let name = sprite_name(&quad.material.sprite);
                    if known.last().is_none_or(|(last, _)| *last != name)
                        && let Some((name, rect)) = sprites.get_key_value(name)
                    {
                        known.push((name, *rect));
                    }
                }
            }
        }
        let mut out = Vec::with_capacity(quads.len());
        for (layer, transform, quad) in quads {
            let middle = [0, 1].map(|i| quad.uv.iter().map(|uv| uv[i]).sum::<f32>() / 4.0);
            let at = known.iter().find(|(_, r)| holds(*r, middle)).copied();
            let Some((name, r)) = at.or_else(|| {
                let (name, r) = sprites.iter().find(|(_, r)| holds(**r, middle))?;
                known.push((name, *r));
                Some((name, *r))
            }) else {
                continue;
            };
            out.push(ItemModelQuad::new(
                quad.pos.map(|p| p.to_array()),
                name.to_owned(),
                quad.uv.map(|[u, v]| {
                    [
                        (u - r.u0) / (r.u1 - r.u0) * 16.0,
                        (v - r.v0) / (r.v1 - r.v0) * 16.0,
                    ]
                }),
                quad.color,
                quad.light,
                quad.foil != Foil::None,
                quad.translucent,
                layer,
                transform,
            ));
        }
        out
    }

    /// Draws one item quad as the item's own are.
    pub(super) fn native_draw_item_quad(
        &self,
        draw: &mut BlockEntityDraw,
        quad: &ItemModelQuad,
    ) -> bool {
        let Some(&r) = self.gui.atlas.sprites.get(sprite_name(&quad.sprite)) else {
            return false;
        };
        let pose = draw.pose();
        let uv = quad.uv.map(|uv| uv.map(|t| t / 16.0));
        let pos = quad
            .corners
            .map(|c| pose.transform_point3(Vec3::from_array(c)));
        if !draw.takes(pos, uv) {
            return false;
        }
        let light = draw.light();
        let mut sink = WorldSink {
            out: draw.vertices_mut(),
            light,
            lights: Some(diffuse_lights(self.nether_lighting())),
            glint: self.glint(),
            tier: 0,
        };
        sink.quad(ItemQuad {
            pos,
            uv: uv.map(|uv| in_atlas(r, uv)),
            foil_uv: uv,
            gui_glint_uv: None,
            normal: super::native_block_entity_draw::quad_normal(pos),
            color: quad.tint,
            foil: match quad.glint {
                true => Foil::Standard,
                false => Foil::None,
            },
            light: quad.light.map(|l| l.min(15)),
            cull_back: true,
            translucent: quad.translucent,
            oit: false,
        });
        true
    }

    /// Draws a blended quad of any of the atlas's textures.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn native_draw_sprite_quad(
        &self,
        draw: &mut BlockEntityDraw,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [f32; 4],
        argb: u32,
        blend: SpriteBlend,
        depth: bool,
    ) -> bool {
        let Some(&r) = self.gui.atlas.sprites.get(sprite_name(sprite)) else {
            return false;
        };
        let pose = draw.pose();
        let uv = rect_corners(uv);
        let pos = corners.map(|c| pose.transform_point3(Vec3::from_array(c)));
        if !draw.takes(pos, uv) {
            return false;
        }
        let layer = match (blend, depth) {
            (SpriteBlend::Additive, true) => gfx::SPRITE_ADDITIVE_OVERLAY,
            (SpriteBlend::Additive, false) => gfx::SPRITE_ADDITIVE_ON_TOP_OVERLAY,
            (_, true) => gfx::SPRITE_ALPHA_OVERLAY,
            (_, false) => gfx::SPRITE_ALPHA_ON_TOP_OVERLAY,
        };
        let [a, red, green, blue] = argb.to_be_bytes();
        let light = draw.light();
        draw.vertices_mut()
            .extend(std::array::from_fn::<_, 4, _>(|i| {
                horizon_client::mesher::Vertex {
                    pos: pos[i].to_array(),
                    uv: in_atlas(r, uv[i]),
                    layer,
                    color: u32::from_be_bytes([a, blue, green, red]),
                    light,
                    normal: [0; 4],
                    glint_uv: [0.0; 2],
                }
            }));
        true
    }
}

#[cfg(test)]
#[path = "native_item_quads/tests.rs"]
mod tests;
