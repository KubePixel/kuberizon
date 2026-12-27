use super::{HudAtlas, MISSING_SPRITE, Rect};
use std::borrow::Cow;

/// The packed key of a GUI sprite id: `minecraft:boss_bar/pink_background` is
/// `gui/sprites/boss_bar/pink_background`, another namespace's `ns:gui/sprites/...`.
pub(super) fn atlas_key_of_gui_sprite(id: &str) -> String {
    match id.split_once(':') {
        Some(("minecraft", path)) => format!("gui/sprites/{path}"),
        Some((namespace, path)) => format!("{namespace}:gui/sprites/{path}"),
        None => format!("gui/sprites/{id}"),
    }
}

impl HudAtlas {
    /// The packed key a mod's `name` means: as given, without `minecraft:` (vanilla's
    /// textures are packed bare), or as a GUI sprite's id. `name` itself when there is none.
    pub fn key_of<'a>(&self, name: &'a str) -> Cow<'a, str> {
        let plain = name.strip_prefix("minecraft:").unwrap_or(name);
        if let Some(key) = [name, plain]
            .into_iter()
            .find(|key| self.sprites.contains_key(*key))
        {
            return Cow::Borrowed(key);
        }
        let gui = atlas_key_of_gui_sprite(name);
        if self.sprites.contains_key(gui.as_str()) {
            Cow::Owned(gui)
        } else {
            Cow::Borrowed(name)
        }
    }
    /// `AtlasGlyphProvider`: the sprite `sprite` of the atlas named `atlas`
    /// (`minecraft:gui` keeps its sprites under `gui/sprites/`), or the missing
    /// sprite when that atlas has none by that name.
    pub fn inline_sprite(&self, atlas: &str, sprite: &str) -> Option<Rect> {
        let plain = sprite.strip_prefix("minecraft:").unwrap_or(sprite);
        let gui = atlas_key_of_gui_sprite(sprite);
        let gui_atlas = atlas.strip_prefix("minecraft:").unwrap_or(atlas) == "gui";
        let (first, second) = if gui_atlas {
            (gui.as_str(), plain)
        } else {
            (plain, gui.as_str())
        };
        self.sprites
            .get(first)
            .or_else(|| self.sprites.get(second))
            .or_else(|| self.sprites.get(MISSING_SPRITE))
            .copied()
    }
    /// `inline_sprite` for an inline atlas object; `None` for any other object.
    pub(super) fn inline_object_sprite(&self, object: &crate::text::InlineObject) -> Option<Rect> {
        match object {
            crate::text::InlineObject::Atlas { atlas, sprite, .. } => {
                self.inline_sprite(atlas, sprite)
            }
            _ => None,
        }
    }
}
