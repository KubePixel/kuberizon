use super::*;
/// The custom entity model variables the mods registered: each owner, name and explanation,
/// in registration order.
pub fn cem_variables() -> &'static [(&'static str, String, String)] {
    installed().map_or(&[], |installed| &installed.keys.cem_variables)
}

/// Registrar operations for custom entity model animation variables.
pub trait CemVariablesRegistrar {
    /// Register `name` (`emfc_sitting`: letters, digits and `_`, not starting with a digit) as a
    /// variable a resource pack's `.jem` animations may read (Entity Model Features'
    /// `registerSingletonAnimationVariable`); `explanation` says what it holds. A mod answers
    /// it per entity per frame in `cem_animation_start`'s `variables`; unanswered, it reads 0.
    /// Called from `Hooks::register`; a malformed name, or one another mod registered, refuses
    /// startup. Client-side: packs load after registration.
    fn register_cem_variable(&mut self, name: &str, explanation: &str);
}
