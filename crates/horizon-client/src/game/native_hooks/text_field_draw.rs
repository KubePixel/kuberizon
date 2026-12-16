use super::*;

impl Game<'_> {
    /// A text field of the game's own screens was drawn this frame (`EditBox.renderWidget`):
    /// `field` as it drew, `layout` its shown character edges, `id` its id from frame to
    /// frame. Draw it with `draw`; `canceled` takes the stock drawing out.
    pub(in crate::game) fn native_text_field_draw(
        &self,
        draw: &mut HudBatch,
        field: &mod_api::TextFieldView,
        layout: &mod_api::TextFieldLayout,
        id: u64,
        canceled: &mut bool,
    ) {
        self.fire_text_field_draw(draw, field, layout, id, canceled);
    }
}

impl Game<'_> {
    /// Starts recording the text fields the open screen draws, when a mod listens to
    /// `text_field_draw`.
    pub(in crate::game) fn record_text_fields(&self) {
        if mod_api::__private::listened(mod_api::HookId::TextFieldDraw) {
            horizon_client::ui::capture_text_fields();
        }
    }
    /// `text_field_draw` for each field recorded since `record_text_fields`; a cancelled one's
    /// stock vertices collapse to nothing.
    pub(in crate::game) fn text_fields_drawn(&self, draw: &mut HudBatch) {
        use crate::game::api_values::TryIntoApi;
        for field in horizon_client::ui::take_drawn_text_fields() {
            let view = mod_api::TextFieldView::from(mod_api::__private::built::TextFieldView {
                rect: field.rect,
                value: field.value,
                cursor: field.cursor,
                highlight: field.highlight,
                max_length: field.max_length,
                scroll: field.scroll,
                focused: field.focused,
                caret_shown: field.caret_shown,
                bordered: field.bordered,
                text_color: field.text_color,
                suggestion: field.suggestion,
                message: field.message,
                hint: field
                    .hint
                    .as_ref()
                    .and_then(|hint| hint.try_into_api().ok()),
                spans: field.spans,
            });
            let layout = mod_api::TextFieldLayout::new(field.scroll, field.edges);
            let mut canceled = false;
            self.native_text_field_draw(draw, &view, &layout, field.id, &mut canceled);
            if canceled && let Some(stock) = draw.vertices.get_mut(field.vertices) {
                for vertex in stock {
                    vertex.pos = [0.0, 0.0];
                }
            }
        }
    }
}
