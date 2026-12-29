//! The game's side of the `draw` area (`horizon-mod-api/src/host/draw.rs`).
use crate::game::{
    Game,
    api_values::TryIntoEngine,
    native_scene::{SceneBlocks, SceneFrame},
};
use mod_api::{prelude::*, *};

/// [`DrawContext`] on the game's `crate::hud::HudBatch`: one per hook call.
pub(crate) struct GameDrawContext<'a, 'g> {
    pub(crate) game: &'a Game<'g>,
    pub(crate) surface: &'a mut crate::hud::HudBatch,
    /// The call's open clips (`push_clip`), closed when the call returns.
    clips: crate::game::gui_clips::GuiClips,
    translations: [[f32; 2]; 9],
    translation_depth: usize,
    /// `AbstractWidget.alpha` of the widgets drawn next (`set_widget_alpha`).
    widget_alpha: f32,
}
impl<'a, 'g> GameDrawContext<'a, 'g> {
    pub(crate) fn new(game: &'a Game<'g>, surface: &'a mut crate::hud::HudBatch) -> Self {
        Self {
            game,
            surface,
            clips: Default::default(),
            translations: [[0.0; 2]; 9],
            translation_depth: 0,
            widget_alpha: 1.0,
        }
    }

    /// Multiplies the alpha of every vertex the widget draw since `start` added by the
    /// widget alpha (`AbstractWidget.getAlpha` applied to its sprite and text colours).
    fn fade_since(&mut self, start: usize) {
        crate::game::native_hooks::fade_vertices(
            &mut self.surface.vertices[start..],
            self.widget_alpha,
        );
    }

    fn translated_at(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [dx, dy] = self.translation();
        [x + dx, y + dy]
    }

    fn translated_rect(&self, [x, y, w, h]: [f32; 4]) -> [f32; 4] {
        let [x, y] = self.translated_at([x, y]);
        [x, y, w, h]
    }

    fn translated_corners(&self, [x0, y0, x1, y1]: [f32; 4]) -> [f32; 4] {
        let [dx, dy] = self.translation();
        [x0 + dx, y0 + dy, x1 + dx, y1 + dy]
    }
}
impl Drop for GameDrawContext<'_, '_> {
    fn drop(&mut self) {
        self.clips.close_all(self.surface);
    }
}
impl DrawContext for GameDrawContext<'_, '_> {
    fn size(&self) -> [f32; 2] {
        self.game.native_size(&*self.surface)
    }
    fn item_model(&mut self, item: ItemKey, model: &str, at: [f32; 2], size: f32) -> bool {
        let Some(item) = mod_api::__private::item_key_id(item) else {
            return false;
        };
        let at = self.translated_at(at);
        self.game
            .native_item_model(&mut *self.surface, item, model, at, size)
    }
    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32) {
        let points = points.map(|point| self.translated_at(point));
        self.game.native_quad(&mut *self.surface, points, argb)
    }
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        let rect = self.translated_rect(rect);
        self.game.native_fill(&mut *self.surface, rect, argb)
    }
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32) {
        let rect = self.translated_rect(rect);
        self.game
            .native_fill_gradient(&mut *self.surface, rect, top, bottom)
    }
    fn sprite(&mut self, name: &str, src: [f32; 4], dst: [f32; 4], tint: Option<u32>) -> bool {
        let dst = self.translated_rect(dst);
        self.game
            .native_sprite(&mut *self.surface, name, src, dst, tint)
    }
    fn item(&mut self, item: ItemKey, at: [f32; 2], size: f32) -> bool {
        let Some(item) = mod_api::__private::item_key_id(item) else {
            return false;
        };
        let at = self.translated_at(at);
        self.game.native_item(&mut *self.surface, item, at, size)
    }
    fn texture(&mut self, id: &str, src: [f32; 4], dst: [f32; 4], tint: Option<u32>) -> bool {
        let dst = self.translated_rect(dst);
        self.game
            .native_texture(&mut *self.surface, id, src, dst, tint)
    }
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
        let at = self.translated_at(at);
        self.game
            .native_text(&mut *self.surface, text, at, argb, shadow)
    }
    fn item_stack(&mut self, stack: &ItemStack, at: [f32; 2], size: f32) -> bool {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return false;
        };
        let at = self.translated_at(at);
        self.game
            .native_item_stack(&mut *self.surface, &stack, at, size)
    }
    fn pipeline_vertices(
        &mut self,
        pipeline: RenderPipelineRef,
        vertices: &[GuiPipelineVertex],
    ) -> Result<(), PipelineDrawError> {
        let translation = self.translation();
        self.game
            .native_gui_pipeline_vertices(&mut *self.surface, pipeline, vertices, translation)
    }
    fn gui_paint(&mut self, draws: &[GuiDraw]) -> Result<(), mod_api::text::TextFormError> {
        let draws = draws.try_into_engine(&())?;
        let translation = self.translation();
        self.game
            .native_gui_paint(&mut *self.surface, &draws, translation);
        Ok(())
    }
    fn gui_nine_slice(&mut self, sprite: &str, rect: [f32; 4], color: u32) {
        let rect = self.translated_rect(rect);
        self.game
            .native_gui_nine_slice(&mut *self.surface, sprite, rect, color)
    }
    fn gui_tooltip(
        &mut self,
        lines: &[Text],
        at: [f32; 2],
    ) -> Result<(), mod_api::text::TextFormError> {
        let lines = lines.try_into_engine(&())?;
        let at = self.translated_at(at);
        self.game.native_gui_tooltip(&mut *self.surface, &lines, at);
        Ok(())
    }
    fn text_width(&self, text: &str) -> f32 {
        self.game.native_text_width(&*self.surface, text)
    }
    fn fluid(&mut self, fluid: &str, at: [f32; 2], size: f32) {
        let at = self.translated_at(at);
        self.game.native_fluid(&mut *self.surface, fluid, at, size)
    }
    fn draw_scene(
        &mut self,
        rect: [f32; 4],
        scene: &mod_api::Scene,
        view: SceneView,
    ) -> Result<(), mod_api::SceneError> {
        let blocks = crate::game::api_values::aggregates::scene_blocks(&scene.blocks)?;
        let rect = self.translated_corners(rect);
        self.game.native_draw_scene(
            &mut *self.surface,
            &SceneBlocks::stationary(&blocks),
            scene,
            SceneFrame::new(rect, view),
        )
    }
    fn draw_scene_with_quads(
        &mut self,
        rect: [f32; 4],
        scene: &Scene,
        view: SceneView,
        quads: &[SceneTexturedQuad],
    ) -> Result<(), SceneWithQuadsError> {
        if !self.game.native_window() {
            return Err(SceneWithQuadsError::Scene(SceneError::Unavailable));
        }
        let rect = self.translated_corners(rect);
        let frame = SceneFrame::new(rect, view).with_textured_quads(&self.game.gui.atlas, quads)?;
        let blocks = crate::game::api_values::aggregates::scene_blocks(&scene.blocks)
            .map_err(SceneWithQuadsError::Scene)?;
        self.game
            .native_draw_scene(
                &mut *self.surface,
                &SceneBlocks::stationary(&blocks),
                scene,
                frame,
            )
            .map_err(SceneWithQuadsError::Scene)
    }
    fn draw_scene_with_sections(
        &mut self,
        rect: [f32; 4],
        scene: &Scene,
        view: SceneView,
        sections: &[SceneSection],
    ) -> Result<(), SceneSectionError> {
        if sections.is_empty() {
            return self.draw_scene(rect, scene, view).map_err(Into::into);
        }
        let cells = crate::game::api_values::aggregates::scene_blocks(&scene.blocks)?;
        let blocks = SceneBlocks::posed(&cells, sections)?;
        self.game.native_draw_scene(
            &mut *self.surface,
            &blocks,
            scene,
            SceneFrame::new(rect, view),
        )?;
        Ok(())
    }
    fn draw_scene_with_overlays(
        &mut self,
        rect: [f32; 4],
        scene: &mod_api::Scene,
        view: SceneView,
        overlays: &[SceneOverlay],
    ) -> Result<(), SceneOverlayError> {
        if !self.game.native_window() {
            return Err(SceneError::Unavailable.into());
        }
        let rect = self.translated_corners(rect);
        let frame = SceneFrame::new(rect, view).with_overlays(overlays)?;
        let blocks = crate::game::api_values::aggregates::scene_blocks(&scene.blocks)?;
        self.game.native_draw_scene(
            &mut *self.surface,
            &SceneBlocks::stationary(&blocks),
            scene,
            frame,
        )?;
        Ok(())
    }
    fn push_clip(&mut self, rect: [f32; 4]) -> Result<(), GuiClipRefusal> {
        let rect = self.translated_rect(rect);
        self.clips.push(self.surface, rect)
    }
    fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
        self.clips.pop(self.surface)
    }
    fn entity(
        &mut self,
        entity: &GuiEntity,
        mut view: GuiEntityView,
    ) -> Result<(), GuiEntityError> {
        view.rect = self.translated_corners(view.rect);
        if let GuiEntityLook::At(at) = view.look {
            view.look = GuiEntityLook::At(self.translated_at(at));
        }
        self.game
            .native_draw_entity(&mut *self.surface, entity, view)
    }
    fn picture_in_picture(
        &mut self,
        element: &PictureInPictureElement,
        rect: [f32; 4],
    ) -> Result<(), PictureInPictureError> {
        let rect = self.translated_corners(rect);
        self.game
            .native_draw_picture_in_picture(&mut *self.surface, element, rect)
    }
    fn draw_menu_background(&mut self, rect: [f32; 4], in_world: bool) {
        let rect = self.translated_rect(rect);
        self.game
            .native_draw_menu_background(&mut *self.surface, rect, in_world)
    }
    fn blur_behind(&mut self) {
        self.game.native_blur_behind(&mut *self.surface)
    }
    fn tiled_sprite(&mut self, sprite: &str, rect: [f32; 4], size: f32, argb: u32) -> bool {
        let rect = self.translated_rect(rect);
        self.game
            .native_tiled_sprite(&mut *self.surface, sprite, rect, size, argb)
    }
    fn gui_draw_item_with(&mut self, stack: &ItemStack, at: [f32; 2], text: Option<&str>) {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return;
        };
        let at = self.translated_at(at);
        self.game
            .native_gui_draw_item_with(&mut *self.surface, &stack, at, text)
    }
    fn widget_button(
        &mut self,
        rect: [f32; 4],
        label: &Text,
        active: bool,
        highlighted: bool,
    ) -> Result<(), mod_api::text::TextFormError> {
        let label = label.try_into_engine(&())?;
        let rect = self.translated_rect(rect);
        let start = self.surface.vertices.len();
        self.game
            .native_widget_button(&mut *self.surface, rect, &label, active, highlighted);
        self.fade_since(start);
        Ok(())
    }
    fn widget_checkbox(
        &mut self,
        rect: [f32; 4],
        label: &Text,
        checked: bool,
        active: bool,
        highlighted: bool,
    ) -> Result<(), mod_api::text::TextFormError> {
        let label = label.try_into_engine(&())?;
        let rect = self.translated_rect(rect);
        let start = self.surface.vertices.len();
        self.game.native_widget_checkbox(
            &mut *self.surface,
            rect,
            &label,
            checked,
            active,
            highlighted,
        );
        self.fade_since(start);
        Ok(())
    }
    fn widget_slider(
        &mut self,
        rect: [f32; 4],
        label: &Text,
        position: f32,
        active: bool,
        highlighted: bool,
    ) -> Result<(), mod_api::text::TextFormError> {
        let label = label.try_into_engine(&())?;
        let rect = self.translated_rect(rect);
        let start = self.surface.vertices.len();
        self.game.native_widget_slider(
            &mut *self.surface,
            rect,
            &label,
            position,
            active,
            highlighted,
        );
        self.fade_since(start);
        Ok(())
    }
    fn widget_text_field(&mut self, field: &TextFieldView) -> TextFieldLayout {
        let rect = self.translated_rect(field.rect);
        let start = self.surface.vertices.len();
        let layout = self
            .game
            .native_widget_text_field(&mut *self.surface, field, rect);
        self.fade_since(start);
        layout
    }
    fn set_widget_alpha(&mut self, alpha: f32) {
        self.widget_alpha = if alpha.is_nan() {
            1.0
        } else {
            alpha.clamp(0.0, 1.0)
        };
    }
    fn text_scrolling(&mut self, text: &str, rect: [i32; 4], color: u32) {
        let [x, y, w, h] = self.translated_rect(rect.map(|v| v as f32));
        self.game.native_text_scrolling(
            &mut *self.surface,
            &horizon_client::text::Text::literal(text),
            [x, y, x + w, y + h],
            color,
        );
    }

    fn push_translation(&mut self) -> bool {
        let translation = self.translation();
        let Some(next) = self.translations.get_mut(self.translation_depth + 1) else {
            return false;
        };
        *next = translation;
        self.translation_depth += 1;
        true
    }
    fn translate(&mut self, by: [f32; 2]) -> bool {
        let translated = self.translated_at(by);
        if !translated.iter().all(|v| v.is_finite()) {
            return false;
        }
        self.translations[self.translation_depth] = translated;
        true
    }
    fn translation(&self) -> [f32; 2] {
        self.translations[self.translation_depth]
    }
    fn pop_translation(&mut self) -> bool {
        let Some(previous) = self.translation_depth.checked_sub(1) else {
            return false;
        };
        self.translation_depth = previous;
        true
    }
    fn game_time_delta_ticks(&self) -> f32 {
        self.game.clock.game_time_delta_ticks()
    }
    fn hotbar_origin(&self) -> Option<[f32; 2]> {
        self.surface.stock_hotbar_origin
    }
    fn gui_draw_item_decorations_with(
        &mut self,
        stack: &ItemStack,
        at: [f32; 2],
        text: Option<&str>,
    ) {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return;
        };
        let at = self.translated_at(at);
        self.game
            .native_gui_draw_item_decorations_with(&mut *self.surface, &stack, at, text)
    }
    fn input_glyph(&mut self, glyph: &InputGlyph, at: [f32; 2], argb: u32) -> bool {
        self.game
            .native_input_glyph_draw(&mut *self.surface, glyph, at, argb)
    }
    fn request_cursor(&mut self, shape: mod_api::CursorShape) {
        use horizon_client::widgets::Cursor;
        use mod_api::CursorShape;
        horizon_client::widgets::request_cursor(match shape {
            CursorShape::Ibeam => Cursor::Ibeam,
            CursorShape::PointingHand => Cursor::PointingHand,
            CursorShape::NotAllowed => Cursor::NotAllowed,
            CursorShape::ResizeNs => Cursor::ResizeNs,
            CursorShape::ResizeEw => Cursor::ResizeEw,
            _ => Cursor::Arrow,
        });
    }
    fn text_highlight(&mut self, rect: [f32; 4], invert: bool) {
        let [x, y, w, h] = self.translated_rect(rect);
        if [x, y, w, h].iter().all(|v| v.is_finite()) {
            let atlas = &self.game.gui.atlas;
            self.surface.text_highlight(atlas, (x, y, w, h), invert);
        }
    }
}
/// [`BlockEntityDrawContext`] on the game's `crate::game::native_block_entity_draw::BlockEntityDraw`.
pub(crate) struct GameBlockEntityDrawContext<'a, 'g> {
    pub(crate) game: &'a Game<'g>,
    pub(crate) surface: &'a mut crate::game::native_block_entity_draw::BlockEntityDraw,
}
impl<'a, 'g> GameBlockEntityDrawContext<'a, 'g> {
    pub(crate) fn new(
        game: &'a Game<'g>,
        surface: &'a mut crate::game::native_block_entity_draw::BlockEntityDraw,
    ) -> Self {
        Self { game, surface }
    }
}
impl BlockEntityDrawContext for GameBlockEntityDrawContext<'_, '_> {
    fn push(&mut self) {
        self.game.native_draw_push(&mut *self.surface)
    }
    fn pop(&mut self) {
        self.game.native_draw_pop(&mut *self.surface)
    }
    fn translate(&mut self, by: [f32; 3]) {
        self.game.native_draw_translate(&mut *self.surface, by)
    }
    fn rotate_about(&mut self, axis: [f32; 3], degrees: f32, pivot: [f32; 3]) {
        self.game
            .native_draw_rotate_about(&mut *self.surface, axis, degrees, pivot)
    }
    fn scale(&mut self, by: [f32; 3]) {
        self.game.native_draw_scale(&mut *self.surface, by)
    }
    fn keep(&mut self) {
        self.game.native_draw_keep(&mut *self.surface)
    }
    fn partial(&self) -> f32 {
        self.game.native_draw_partial(&*self.surface)
    }
    fn render_data(&self, key: &str) -> Option<mod_api::RenderValue> {
        self.game.native_draw_render_data(&*self.surface, key)
    }
    fn level_render_data(&self, key: &str) -> Option<mod_api::RenderValue> {
        self.game.native_draw_level_render_data(&*self.surface, key)
    }
    fn game_time(&self) -> i64 {
        self.game.native_draw_game_time(&*self.surface)
    }
    fn animation_time(&self) -> f64 {
        self.game.native_draw_animation_time(&*self.surface)
    }
    fn light(&self) -> u32 {
        self.game.native_draw_light(&*self.surface)
    }
    fn set_light(&mut self, light: u32) {
        self.game.native_draw_set_light(&mut *self.surface, light)
    }
    fn set_glint(&mut self, glint: bool) {
        self.game.native_draw_set_glint(&mut *self.surface, glint)
    }
    fn quad(&mut self, sprite: &str, corners: [[f32; 3]; 4], uv: [f32; 4], tint: u32) -> bool {
        self.game
            .native_draw_quad(&mut *self.surface, sprite, corners, uv, tint)
    }
    fn cube(
        &mut self,
        from: [f32; 3],
        to: [f32; 3],
        faces: [Option<CubeFace<'_>>; 6],
        tint: u32,
    ) -> bool {
        self.game
            .native_draw_cube(&mut *self.surface, from, to, faces, tint)
    }
    fn block(&mut self, block: BlockKey, properties: &[(&str, &str)]) -> bool {
        let Some(block) = mod_api::__private::block_key_id(block) else {
            return false;
        };
        self.game
            .native_draw_block(&mut *self.surface, block, properties)
    }
    fn mul_pose(&mut self, matrix: [f32; 12]) -> bool {
        self.surface.mul_pose(matrix)
    }
    fn block_state(&mut self, state: BlockState, pos: Option<[i32; 3]>) -> bool {
        let Ok(state) = state.try_into_engine(&()) else {
            return false;
        };
        self.game
            .native_draw_block_state(&mut *self.surface, state, pos)
    }
    fn breaking_block(&mut self, block: BlockKey, properties: &[(&str, &str)], stage: u8) -> bool {
        let Some(block) = mod_api::__private::block_key_id(block) else {
            return false;
        };
        self.game
            .native_draw_breaking_block(&mut *self.surface, block, properties, stage)
    }
    fn item(
        &mut self,
        stack: &ItemStack,
        display: ItemDisplayContext,
        owner_yaw: Option<f32>,
        seed: i32,
    ) -> bool {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return false;
        };
        let Ok(display) = display.try_into_engine(self.game.items()) else {
            return false;
        };
        self.game
            .native_draw_item(&mut *self.surface, &stack, display, owner_yaw, seed)
    }
    fn item_bounds(
        &mut self,
        stack: &ItemStack,
        display: ItemDisplayContext,
    ) -> Option<[[f32; 3]; 2]> {
        let stack = crate::game::api_values::stack_value(stack).ok()?;
        let display = display.try_into_engine(self.game.items()).ok()?;
        self.game.native_draw_item_bounds(&stack, display)
    }
    fn item_held(
        &mut self,
        stack: &ItemStack,
        display: ItemDisplayContext,
        holder: ItemHolder,
    ) -> bool {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return false;
        };
        let Ok(display) = display.try_into_engine(self.game.items()) else {
            return false;
        };
        self.game
            .native_draw_item_held(&mut *self.surface, &stack, display, holder)
    }
    fn item_quads(
        &self,
        stack: &ItemStack,
        display: ItemDisplayContext,
        holder: Option<ItemHolder>,
    ) -> Vec<ItemModelQuad> {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return Vec::new();
        };
        let Ok(display) = display.try_into_engine(self.game.items()) else {
            return Vec::new();
        };
        self.game.native_draw_item_quads(&stack, display, holder)
    }
    fn item_quad(&mut self, quad: &ItemModelQuad) -> bool {
        self.game.native_draw_item_quad(&mut *self.surface, quad)
    }
    fn sprite_quad(
        &mut self,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [f32; 4],
        argb: u32,
        blend: SpriteBlend,
        depth: bool,
    ) -> bool {
        self.game.native_draw_sprite_quad(
            &mut *self.surface,
            sprite,
            corners,
            uv,
            argb,
            blend,
            depth,
        )
    }
    fn spin(&mut self, axis: [f32; 3], pivot: [f32; 3], degrees_per_tick: f32, phase: f32) {
        self.game
            .native_draw_spin(&mut *self.surface, axis, pivot, degrees_per_tick, phase)
    }
    fn still(&mut self) {
        self.game.native_draw_still(&mut *self.surface)
    }
    fn model(&mut self, model: ModelRef, tint: u32) -> Result<(), ModelError> {
        self.game.native_draw_model(&mut *self.surface, model, tint)
    }
    fn text(
        &mut self,
        text: &Text,
        at: [f32; 2],
        color: u32,
        glowing: bool,
        outline: Option<u32>,
    ) -> Result<f32, mod_api::text::TextFormError> {
        let text = text.try_into_engine(&())?;
        Ok(self
            .game
            .native_draw_text(&mut *self.surface, &text, at, color, glowing, outline, 0))
    }
    fn text_on(
        &mut self,
        text: &Text,
        at: [f32; 2],
        color: u32,
        background: u32,
        glowing: bool,
    ) -> Result<f32, mod_api::text::TextFormError> {
        let text = text.try_into_engine(&())?;
        Ok(self.game.native_draw_text(
            &mut *self.surface,
            &text,
            at,
            color,
            glowing,
            None,
            background,
        ))
    }
    fn to_model(&mut self) -> bool {
        self.surface.to_model()
    }
    fn smooth_quad(
        &mut self,
        sprite: &str,
        corners: [[f32; 3]; 4],
        normals: [[f32; 3]; 4],
        uv: [[f32; 2]; 4],
        colors: [u32; 4],
    ) -> bool {
        self.game
            .native_draw_smooth_quad(&mut *self.surface, sprite, corners, normals, uv, colors)
    }
    fn terrain_model(
        &mut self,
        model: ModelRef,
        options: TerrainModelOptions<'_>,
    ) -> Result<(), TerrainModelError> {
        self.game
            .native_draw_terrain_model(&mut *self.surface, model, options)
    }
    fn text_width(&self, text: &Text) -> Result<f32, mod_api::text::TextFormError> {
        let text = text.try_into_engine(&())?;
        Ok(self.game.native_draw_text_width(&*self.surface, &text))
    }
    fn model_part(&mut self, part: &ModelPart, sprite: &str, tint: u32) -> bool {
        self.game
            .native_draw_model_part(&mut *self.surface, part, sprite, tint)
    }
    fn fluid_box(
        &mut self,
        stack: &FluidStack,
        bounds: [f32; 6],
        options: FluidBoxOptions,
    ) -> Result<(), FluidBoxError> {
        self.game
            .native_draw_fluid_box(&mut *self.surface, stack, bounds, options)
    }
    fn fluid_box_sprite(
        &mut self,
        sprite: &str,
        argb: u32,
        bounds: [f32; 6],
        options: FluidBoxOptions,
    ) -> Result<(), FluidBoxError> {
        self.game
            .native_draw_fluid_box_sprite(&mut *self.surface, sprite, argb, bounds, options)
    }
}
/// [`CameraDrawContext`] on the game's `crate::screen_effects::CameraQuads`.
pub(crate) struct GameCameraDrawContext<'a, 'g> {
    pub(crate) game: &'a Game<'g>,
    pub(crate) surface: &'a mut crate::screen_effects::CameraQuads,
}
impl<'a, 'g> GameCameraDrawContext<'a, 'g> {
    pub(crate) fn new(
        game: &'a Game<'g>,
        surface: &'a mut crate::screen_effects::CameraQuads,
    ) -> Self {
        Self { game, surface }
    }
}
impl CameraDrawContext for GameCameraDrawContext<'_, '_> {
    fn quad(&mut self, corners: [[f32; 3]; 4], argb: u32) -> bool {
        self.game
            .native_camera_quad(&mut *self.surface, corners, argb)
    }
    fn sprite(&mut self, name: &str, corners: [[f32; 3]; 4], uv: [[f32; 2]; 4], argb: u32) -> bool {
        self.game
            .native_camera_sprite(&mut *self.surface, name, corners, uv, argb)
    }
}
/// [`WorldDrawContext`] on the game's `crate::world_geometry::WorldGeometry`.
pub(crate) struct GameWorldDrawContext<'a, 'g> {
    pub(crate) game: &'a Game<'g>,
    pub(crate) surface: &'a mut crate::world_geometry::WorldGeometry,
}
impl<'a, 'g> GameWorldDrawContext<'a, 'g> {
    pub(crate) fn new(
        game: &'a Game<'g>,
        surface: &'a mut crate::world_geometry::WorldGeometry,
    ) -> Self {
        Self { game, surface }
    }
}
impl WorldDrawContext for GameWorldDrawContext<'_, '_> {
    fn draw_instance_group(&mut self, group: InstanceGroupRef) -> Result<(), GroupError> {
        self.game.draw_instance_group(self.surface, group)
    }
    fn lines(&mut self, lines: &[WorldLine]) -> Result<(), DrawError> {
        self.game.native_world_draw_lines(&mut *self.surface, lines)
    }
    fn quads(&mut self, quads: &[WorldQuad]) -> Result<(), DrawError> {
        self.game.native_world_draw_quads(&mut *self.surface, quads)
    }
    fn beam(&mut self, beam: &WorldBeam) -> Result<(), DrawError> {
        self.game.native_world_draw_beam(&mut *self.surface, beam)
    }
    fn text(&mut self, text: &WorldText) -> Result<(), DrawError> {
        self.game
            .native_world_draw_text(&mut *self.surface, text, None)
    }
    fn pipeline_quads(
        &mut self,
        pipeline: RenderPipelineRef,
        quads: &[PipelineQuad],
    ) -> Result<(), PipelineDrawError> {
        self.game
            .native_world_draw_pipeline_quads(&mut *self.surface, pipeline, quads, &[])
    }
    fn pipeline_quads_with(
        &mut self,
        pipeline: RenderPipelineRef,
        quads: &[PipelineQuad],
        params: &[[f32; 4]],
    ) -> Result<(), PipelineDrawError> {
        self.game
            .native_world_draw_pipeline_quads(&mut *self.surface, pipeline, quads, params)
    }
    fn pipeline_quads_textured(
        &mut self,
        pipeline: RenderPipelineRef,
        texture: &str,
        quads: &[PipelineQuad],
        params: &[[f32; 4]],
    ) -> bool {
        self.game.native_world_draw_pipeline_quads_textured(
            &mut *self.surface,
            pipeline,
            texture,
            quads,
            params,
        )
    }
    fn usage(&self) -> WorldDrawUsage {
        self.game.native_world_draw_usage(&*self.surface)
    }
    fn draw_model_instances(
        &mut self,
        model: ModelRef,
        instances: &[ModelInstance],
    ) -> Result<(), InstanceError> {
        self.game
            .native_world_draw_model_instances(&mut *self.surface, model, instances)
    }
    fn draw_item(
        &mut self,
        stack: &ItemStack,
        display: ItemDisplayContext,
        transform: [f32; 12],
    ) -> bool {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return false;
        };
        let Ok(display) = display.try_into_engine(self.game.items()) else {
            return false;
        };
        self.game
            .native_pip_item(&mut *self.surface, &stack, display, transform)
    }
    fn draw_block(
        &mut self,
        block: BlockKey,
        properties: &[(&str, &str)],
        transform: [f32; 12],
    ) -> bool {
        let Some(block) = mod_api::__private::block_key_id(block) else {
            return false;
        };
        self.game
            .native_pip_block(&mut *self.surface, block, properties, transform)
    }
    fn draw_sprite(
        &mut self,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [f32; 4],
        tint: u32,
        transform: [f32; 12],
    ) -> bool {
        self.game
            .native_pip_sprite(&mut *self.surface, sprite, corners, uv, tint, transform)
    }
    fn draw_text(
        &mut self,
        text: &Text,
        transform: [f32; 12],
        color: u32,
        outline: Option<u32>,
    ) -> Result<f32, mod_api::text::TextFormError> {
        let text = text.try_into_engine(&())?;
        Ok(self
            .game
            .native_pip_text(&mut *self.surface, &text, transform, color, outline))
    }
    fn draw_entity(
        &mut self,
        entity: &GuiEntity,
        view: GuiEntityView,
    ) -> Result<(), GuiEntityError> {
        self.game
            .native_pip_draw_entity(&mut *self.surface, entity, view)
    }
    fn draw_block_entity(&mut self, state: BlockState, pos: [i32; 3]) -> bool {
        let Ok(state) = state.try_into_engine(&()) else {
            return false;
        };
        self.game
            .native_world_draw_block_entity(&mut *self.surface, state, pos)
    }
    fn draw_model_lit(
        &mut self,
        model: ModelRef,
        instance: &ModelInstance,
        shade: TerrainShade,
    ) -> Result<(), InstanceError> {
        self.game
            .native_world_draw_model(&mut *self.surface, model, instance, shade)
    }
    fn draw_block_lit(
        &mut self,
        state: BlockState,
        pos: [i32; 3],
        instance: &ModelInstance,
        shade: TerrainShade,
    ) -> Result<(), InstanceError> {
        let state = state
            .try_into_engine(&())
            .map_err(|_| InstanceError::Model(mod_api::ModelError::UnknownModel))?;
        self.game
            .native_world_draw_state(&mut *self.surface, state, pos, instance, shade)
    }
    fn draw_item_lit(
        &mut self,
        stack: &ItemStack,
        display: ItemDisplayContext,
        origin: [f64; 3],
        transform: [f32; 12],
        light: LightCoords,
    ) -> bool {
        let Ok(stack) = crate::game::api_values::stack_value(stack) else {
            return false;
        };
        let Ok(display) = display.try_into_engine(self.game.items()) else {
            return false;
        };
        let place = (&origin, &transform, light);
        self.game
            .native_world_draw_item(&mut *self.surface, &stack, display, place)
    }
    fn draw_sprite_lit(
        &mut self,
        sprite: &str,
        corners: [[f32; 3]; 4],
        uv: [f32; 4],
        tint: u32,
        origin: [f64; 3],
        transform: [f32; 12],
        light: LightCoords,
    ) -> bool {
        let place = (&origin, &transform, light);
        self.game
            .native_world_draw_sprite(&mut *self.surface, sprite, (corners, uv, tint), place)
    }
    fn quads_lit(&mut self, quads: &[WorldQuad], light: LightCoords) -> Result<(), DrawError> {
        self.game
            .native_world_draw_quads_lit(&mut *self.surface, quads, self.game.at_light(light))
    }
    fn text_lit(&mut self, text: &WorldText, light: LightCoords) -> Result<(), DrawError> {
        self.game
            .native_world_draw_text(&mut *self.surface, text, Some(self.game.at_light(light)))
    }
    fn textured_quads(
        &mut self,
        texture: &str,
        quads: &[PipelineQuad],
        light: LightCoords,
    ) -> bool {
        self.game
            .native_world_draw_textured_quads(&mut *self.surface, texture, quads, light)
    }
}
