use super::*;
use crate::game::{
    HudBatch, api_values::TryIntoApi, host::draw::GameDrawContext, inventory_slots::pose_item_since,
};

impl Game<'_> {
    /// A hotbar slot is about to draw its item: a mod scales, moves or hides it, or paints under
    /// it.
    pub(in crate::game) fn native_hotbar_item_draw(
        &self,
        call: mod_api::__private::HotbarItemDrawCall<'_>,
    ) {
        self.fire_hotbar_item_draw(call);
    }
}

impl Game<'_> {
    /// `Hud.extractSlot`: `stack` of hotbar slot `slot` (40 the off hand) at `at`, squeezed by its
    /// pop time less `partial`, as the mods' `hotbar_item_draw` leaves it.
    pub(in crate::game) fn draw_hotbar_item(
        &self,
        batch: &mut HudBatch,
        slot: u32,
        stack: Option<&ItemStack>,
        at: [i32; 2],
        partial: f32,
    ) {
        let [x, y] = at.map(|v| v as f32);
        let pop = self.hotbar_pop[if slot == 40 { 9 } else { slot as usize }];
        let vanilla_pop = (f32::from(pop) - partial).max(0.0);
        let (mut pop, mut scale, mut offset, mut hidden, mut decorations_scale) =
            (vanilla_pop, 1.0f32, [0.0f32; 2], false, 1.0f32);
        if mod_api::__private::listened(mod_api::HookId::HotbarItemDraw) {
            let api_stack = stack.and_then(|s| s.try_into_api().ok());
            self.native_hotbar_item_draw(mod_api::__private::HotbarItemDrawCall {
                draw: &mut GameDrawContext::new(self, batch),
                slot,
                stack: api_stack.as_ref(),
                selected: slot as usize == self.selected,
                at: [x, y],
                partial,
                pop: &mut pop,
                scale: &mut scale,
                offset: &mut offset,
                hidden: &mut hidden,
                decorations_scale: &mut decorations_scale,
            });
            if !pop.is_finite() {
                pop = vanilla_pop;
            }
        }
        let Some(stack) = stack.filter(|_| !hidden) else {
            return;
        };
        let start = batch.vertices.len();
        self.draw_item_model(batch, stack, x, y);
        if pop > 0.0 {
            // translate(x + 8, y + 12), scale(1 / squeeze, (squeeze + 1) / 2), and back.
            let squeeze = 1.0 + pop / 5.0;
            for v in &mut batch.vertices[start..] {
                v.pos[0] = x + 8.0 + (v.pos[0] - x - 8.0) / squeeze;
                v.pos[1] = y + 12.0 + (v.pos[1] - y - 12.0) * (squeeze + 1.0) / 2.0;
            }
        }
        let decorations = batch.vertices.len();
        self.draw_item_decorations(batch, stack, x, y, None);
        let own = (decorations_scale != 1.0 && decorations_scale.is_finite())
            .then_some(([0.0; 2], decorations_scale));
        pose_item_since(batch, decorations, x, y, own);
        let finite = offset.iter().all(|v| v.is_finite()) && scale.is_finite();
        let pose = (finite && (offset != [0.0; 2] || scale != 1.0)).then_some((offset, scale));
        pose_item_since(batch, start, x, y, pose);
    }
}
