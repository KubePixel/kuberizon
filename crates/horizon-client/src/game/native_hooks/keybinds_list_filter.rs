use super::*;

impl Game<'_> {
    /// The Key Binds page lists `binds`; mods set `shown` (`KeyBindsList` filtered by a mod).
    /// Client-side.
    pub(in crate::game) fn native_keybinds_list_filter(
        &self,
        search: &str,
        binds: &[mod_api::RegisteredKeyBind],
        shown: &mut Vec<bool>,
    ) {
        self.fire_keybinds_list_filter(search, binds, shown);
    }

    /// Ask `keybinds_list_filter` while the Key Binds page shows, and relist it when the rows
    /// the mods hide changed. Nothing while no mod listens: the page keeps its own search.
    pub(in crate::game) fn refresh_keybinds_filter(&mut self) {
        use horizon_client::options_ui::Page;
        let listened = mod_api::__private::listened(mod_api::HookId::KeybindsListFilter);
        let hidden = (listened
            && self.screen == Screen::Options
            && self.ui.options.page() == Page::KeyBinds)
            .then(|| {
                let search = self.ui.options.settings_search_text().to_owned();
                let binds = self.all_keybinds();
                let query = search.to_lowercase();
                let mut shown: Vec<bool> = binds
                    .iter()
                    .map(|b| query.is_empty() || b.label.to_lowercase().contains(&query))
                    .collect();
                self.native_keybinds_list_filter(&search, &binds, &mut shown);
                hidden_rows(&binds, &shown)
            });
        if hidden != self.ui.options.keybind_hidden {
            self.ui.options.keybind_hidden = hidden;
            self.ui.options.layout_changed();
        }
    }
}

/// The `(owner, id)` of each bind a mod left unshown; a missing entry is shown.
fn hidden_rows(
    binds: &[mod_api::RegisteredKeyBind],
    shown: &[bool],
) -> std::collections::HashSet<(String, String)> {
    binds
        .iter()
        .enumerate()
        .filter(|(i, _)| shown.get(*i) == Some(&false))
        .map(|(_, b)| (b.owner.clone(), b.id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_bind_a_mod_leaves_unshown_is_hidden_and_a_missing_entry_is_shown() {
        let bind = |owner: &str, id: &str| {
            let mut b = mod_api::RegisteredKeyBind::default();
            b.owner = owner.to_owned();
            b.id = id.to_owned();
            b
        };
        let binds = [
            bind("", "key.jump"),
            bind("", "key.sneak"),
            bind("autofish", "toggle"),
        ];
        let hidden = super::hidden_rows(&binds, &[true, false]);
        assert_eq!(
            hidden,
            [(String::new(), "key.sneak".to_owned())]
                .into_iter()
                .collect()
        );
    }
}
