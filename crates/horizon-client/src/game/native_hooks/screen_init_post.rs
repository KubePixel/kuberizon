use super::*;

/// The hook points. Each does nothing in Horizon.
impl Game<'_> {
    /// A screen was observed opening or changing rectangle, at most once per frame
    /// (`ScreenEvent.Init.Post`); mods push the buttons they add to it to `buttons`.
    pub(in crate::game) fn native_screen_init_post(
        &self,
        screen: &ScreenView<'_>,
        buttons: &mut Vec<mod_api::Answered<mod_api::ScreenButton>>,
    ) {
        self.fire_screen_init_post(screen, buttons);
    }
}

impl Game<'_> {
    /// `screen_init_post` for `screen`; the buttons mods add replace the ones it had.
    pub(in crate::game) fn screen_init_posted(&self, screen: &ScreenView<'_>) {
        use crate::game::api_values::TryIntoEngine;
        let mut answered = Vec::new();
        self.native_screen_init_post(screen, &mut answered);
        let (buttons, actions) = answered
            .into_iter()
            .filter(|b| b.answer.rect.iter().all(|v| v.is_finite()))
            .filter_map(|b| {
                let label = b.answer.label.try_into_engine(&()).ok()?;
                Some(((b.mod_id, b.answer.rect, label), b.answer.action))
            })
            .unzip();
        *self.screen_state.buttons.borrow_mut() = crate::game::screen_build::ModButtons {
            screen: screen.id,
            page: self.options_page(),
            buttons,
            actions,
        };
    }
    /// The mods' buttons of the screen open now (`screen.id`): none once another screen, or
    /// another Options page, shows.
    fn mod_buttons_shown(&self, screen: &str) -> bool {
        let buttons = self.screen_state.buttons.borrow();
        !buttons.buttons.is_empty()
            && buttons.screen == screen
            && buttons.page == self.options_page()
    }
    /// Draws the mods' buttons over `screen`, after it drew itself.
    pub(in crate::game) fn draw_mod_buttons(&self, batch: &mut HudBatch, screen: &ScreenView<'_>) {
        if !self.mod_buttons_shown(screen.id) {
            return;
        }
        let [mx, my] = screen.mouse;
        for (_, [x, y, w, h], label) in &self.screen_state.buttons.borrow().buttons {
            let hovered = mx >= *x && mx < x + w && my >= *y && my < y + h;
            self.native_widget_button(batch, [*x, *y, *w, *h], label, true, hovered);
        }
    }
    /// Whether the mods' buttons are on the screen open now, so it is drawn with its hooks.
    pub(super) fn mod_buttons_listed(&self) -> bool {
        !self.screen_state.buttons.borrow().buttons.is_empty()
    }
    /// A left press at the pointer on a button a mod added to the open screen: the click sound
    /// and that mod's own screen over this one (`open_mod_screen_over`), or its button's action
    /// (`screen_button_pressed`). False when no button is there.
    pub(in crate::game) fn press_mod_button(&mut self) -> bool {
        let Some(screen) = self.screen_view_now().map(|view| view.id) else {
            return false;
        };
        self.press_mod_button_on(screen)
    }
    /// `press_mod_button` with `screen` the one open.
    pub(in crate::game) fn press_mod_button_on(&mut self, screen: &str) -> bool {
        if !self.mod_buttons_shown(screen) {
            return false;
        }
        let [mx, my] = self.cursor();
        let pressed = {
            let shown = self.screen_state.buttons.borrow();
            let mut buttons = shown.buttons.iter().zip(&shown.actions);
            buttons.find_map(|((owner, [x, y, w, h], _), action)| {
                (mx >= *x && mx < x + w && my >= *y && my < y + h).then_some((*owner, *action))
            })
        };
        let Some((owner, action)) = pressed else {
            return false;
        };
        self.audio.play_button_click();
        if let Some(action) = action {
            self.native_screen_button_pressed(owner, screen, action);
        } else {
            self.open_mod_screen_over(owner);
        }
        true
    }
    /// Opens mod `mod_id`'s own screen over the screen open now, as
    /// `Minecraft.setScreen(new Screen(parent))` does for a button of a NeoForge mod: the screen
    /// hooks fire over it as over a screen `mod_screen_open` opened, it pauses a single-player
    /// game (`Screen.isPauseScreen`), and Escape comes back to the screen it opened over. Over
    /// the title screen too. False when it cannot open: no window, a book, sign editor or prompt
    /// up, a world loading, no player in a world, or `screen_opening` kept the open screen.
    pub(in crate::game) fn open_mod_screen_over(&mut self, mod_id: &str) -> bool {
        self.renderer.is_some() && self.put_mod_screen_over(mod_id)
    }
    /// `open_mod_screen_over` where there is a window.
    pub(in crate::game) fn put_mod_screen_over(&mut self, mod_id: &str) -> bool {
        if self.lan_acting.is_some()
            || self.screen_over_playing()
            || self.remote_loading()
            || (self.title.is_none() && self.player.is_none())
        {
            return false;
        }
        if self.mod_screen().is_some() {
            return self.put_over_mod_screen(mod_id);
        }
        let parent = self.screen;
        self.native_mod_screen = Some(mod_id.to_owned());
        self.native_mod_screens_under.clear();
        self.set_screen(Screen::Mod);
        if self.mod_screen() != Some(mod_id) {
            if self.screen != Screen::Mod {
                self.native_mod_screen = None;
            }
            return false;
        }
        self.native_mod_screen_pauses = true;
        self.native_mod_screen_parent = (parent != Screen::Playing).then_some(parent);
        self.native_mod_screen_for_packs = false;
        true
    }
}
