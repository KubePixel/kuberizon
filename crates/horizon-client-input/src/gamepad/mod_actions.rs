//! The keys mods register (`Registrar::register_key_mapping`), as actions of the pad: bound in
//! the binds list and put in radial slots by `<mod id>:<key id>`. None has a default button.
use std::sync::RwLock;

/// A mod's key as a pad action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModAction {
    /// `<mod id>:<key id>`: no vanilla mapping has a colon.
    pub name: &'static str,
    /// Its label's translation key.
    pub label: &'static str,
}

static REGISTERED: RwLock<&'static [ModAction]> = RwLock::new(&[]);
static NAMES: RwLock<Vec<&'static str>> = RwLock::new(Vec::new());

/// `text` for the life of the game, kept once: the mods' names, and those the settings file has.
pub(super) fn intern(text: &str) -> &'static str {
    let mut names = NAMES.write().unwrap_or_else(|e| e.into_inner());
    match names.iter().find(|n| **n == text) {
        Some(name) => name,
        None => {
            let name: &'static str = Box::leak(text.into());
            names.push(name);
            name
        }
    }
}

/// Sets the loaded mods' keys: owner, id and label of each.
pub fn set_mod_actions<'a>(keys: impl IntoIterator<Item = (&'a str, &'a str, &'a str)>) {
    let actions: Vec<ModAction> = keys
        .into_iter()
        .map(|(owner, id, label)| ModAction {
            name: intern(&format!("{owner}:{id}")),
            label: intern(label),
        })
        .collect();
    if actions != mod_actions() {
        *REGISTERED.write().unwrap_or_else(|e| e.into_inner()) = Box::leak(actions.into());
    }
}

/// The loaded mods' keys, in registration order.
pub fn mod_actions() -> &'static [ModAction] {
    *REGISTERED.read().unwrap_or_else(|e| e.into_inner())
}

/// The loaded mod's key called `name`.
pub fn mod_action(name: &str) -> Option<&'static ModAction> {
    mod_actions().iter().find(|a| a.name == name)
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    #[test]
    fn a_mods_key_takes_a_button_and_keeps_it_while_its_mod_is_gone() {
        let name = "padtest:key.padtest.zoom";
        let mut s = PadSettings::default();
        assert_eq!(s.binding(name), None);
        s.bind(name, Some(Button::South));
        // Not loaded: it neither runs nor shares the button, and the file keeps it.
        assert_eq!(s.actions_of(Button::South), ["key.jump"]);
        let text = s.serialize();
        assert!(
            text.contains("bind_padtest:key.padtest.zoom:south\n"),
            "{text}"
        );
        let mut read = PadSettings::parse(&text);
        assert_eq!(read.binding(name), Some(Button::South));

        set_mod_actions([("padtest", "key.padtest.zoom", "key.padtest.zoom")]);
        assert_eq!(read.actions_of(Button::South), ["key.jump", name]);
        assert!(read.conflicts("key.jump") && !read.is_default(name));
        let slot = crate::radial::Slot::Missing(name.to_owned());
        assert_eq!(slot.mod_action().map(|a| a.label), Some("key.padtest.zoom"));
        assert_eq!(action_caption(name), "key.padtest.zoom");
        read.reset_binding(name);
        assert_eq!(read, PadSettings::default());
        // A button this game doesn't know stays as it was saved.
        let odd = PadSettings::parse("bindLayout:2\nbind_padtest:x:paddle\n").serialize();
        assert!(odd.contains("bind_padtest:x:paddle\n"), "{odd}");
    }
}
