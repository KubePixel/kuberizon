//! Special item drawers (`SpecialModelRenderers::register_drawer`, GeckoLib's `GeoItemRenderer`):
//! a code-drawn item draws through the shared drawing boundary (`BlockEntityDrawContext`) each
//! time a layer of its special model is submitted, in every context that submits items: GUI
//! slots, first- and third-person hands, dropped items, item frames, armour stands, mobs and
//! heads. What it drew arrives as quads under the pose the layer was submitted with, and goes to
//! the context's own sink, so each context lights and projects it as it does any item.
use super::{
    Game, host::draw::GameBlockEntityDrawContext, native_block_entity_draw::BlockEntityDraw,
    native_special_renderers::DrawerCall,
};
use glam::{Mat4, Vec3};
use horizon_assets::item_model::DisplayContext;
use horizon_client::{
    block_entity_render::diffuse_lights,
    item_render::{Foil, ItemQuad, ItemSink},
    mesher::Vertex,
};
use std::sync::atomic::Ordering;

/// The API's name of an item display context.
fn api_display(display: DisplayContext) -> mod_api::ItemDisplayContext {
    use mod_api::ItemDisplayContext as Api;
    match display {
        DisplayContext::None => Api::None,
        DisplayContext::ThirdPersonLeftHand => Api::ThirdPersonLeftHand,
        DisplayContext::ThirdPersonRightHand => Api::ThirdPersonRightHand,
        DisplayContext::FirstPersonLeftHand => Api::FirstPersonLeftHand,
        DisplayContext::FirstPersonRightHand => Api::FirstPersonRightHand,
        DisplayContext::Head => Api::Head,
        DisplayContext::Gui => Api::Gui,
        DisplayContext::Ground => Api::Ground,
        DisplayContext::Fixed => Api::Fixed,
        DisplayContext::OnShelf => Api::OnShelf,
    }
}

/// The item quads of the vertices a draw context made, four to a quad (what `quad`, `cube` and
/// `model_part` push): the vertex colour is ABGR, the item sink's ARGB, and block light in a
/// vertex's light raises the quad's emission.
fn item_quads(vertices: &[Vertex]) -> impl Iterator<Item = ItemQuad> + '_ {
    vertices.as_chunks::<4>().0.iter().map(|quad| {
        let pos: [Vec3; 4] = std::array::from_fn(|i| Vec3::from_array(quad[i].pos));
        let normal = (pos[1] - pos[0]).cross(pos[2] - pos[0]).normalize_or_zero();
        let normal = if normal == Vec3::ZERO {
            (pos[2] - pos[1])
                .cross(pos[3] - pos[1])
                .normalize_or(Vec3::Y)
        } else {
            normal
        };
        let uv: [[f32; 2]; 4] = std::array::from_fn(|i| quad[i].uv);
        let [a, b, g, r] = quad[0].color.to_be_bytes();
        ItemQuad {
            pos,
            uv,
            foil_uv: uv,
            gui_glint_uv: None,
            normal,
            color: u32::from_be_bytes([a, r, g, b]),
            foil: Foil::None,
            light: [((quad[0].light >> 8 & 0xFF) / 16) as u8, 0],
            cull_back: false,
            // The item sinks know no sprite quad's blend: both kinds draw by their alpha.
            translucent: horizon_client::gfx::is_sprite_quad(quad[0].layer),
            oit: false,
        }
    })
}

impl Game<'_> {
    /// Asks the drawer of `call` to draw its stack in `display` under `pose` (the layer's matrix,
    /// the model's corner as the origin, after the display transform) and adds what it drew to
    /// `sink`. An `Err`, a panic or a refused wasm call drops what it drew, logs once and asks
    /// the type's drawer no more until resources reload, so its items draw nothing meanwhile.
    pub(in crate::game) fn submit_item_drawer(
        &self,
        call: &DrawerCall,
        display: DisplayContext,
        pose: Mat4,
        sink: &mut dyn ItemSink,
    ) {
        let failed = &call.drawer.failed;
        if failed.load(Ordering::Relaxed) {
            return;
        }
        let (world, window) = self.frame_partial_ticks();
        let partial = if display == DisplayContext::Gui {
            window
        } else {
            world
        };
        let age = self.animation_time();
        let mut draw = BlockEntityDraw::posed(
            partial,
            self.world.game_time,
            0,
            [0; 3],
            pose,
            diffuse_lights(false),
            Vec::new(),
        )
        .animated(age)
        .unshaded();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            call.drawer.inner.submit(
                &call.stack,
                api_display(display),
                partial,
                age as f32,
                &mut GameBlockEntityDrawContext::new(self, &mut draw),
            )
        }))
        .unwrap_or_else(|_| Err("it panicked".into()));
        if let Err(error) = result {
            if !failed.swap(true, Ordering::Relaxed) {
                log::warn!(
                    "Horizon: the special item drawer of {} failed ({error}); its items draw nothing until resources reload",
                    call.kind
                );
            }
            return;
        }
        for quad in item_quads(&draw.into_vertices()) {
            sink.quad(quad);
        }
    }
}
