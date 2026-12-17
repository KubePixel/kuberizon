//! Concrete authoring extracted verbatim from the vocabulary layer.
use super::*;

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn cem_variables_are_owned_named_and_unique() {
        let mut registrar = super::PartRegistrar::new("emfc");
        registrar.register_cem_variable("emfc_sitting", "1 while sitting");
        registrar.register_cem_variable("emfc_sitting", "again");
        registrar.register_cem_variable("2bad", "");
        registrar.register_cem_variable("var.x", "");
        registrar.mod_id = "other";
        registrar.register_cem_variable("emfc_sitting", "taken");
        assert_eq!(registrar.refused.len(), 4);
        assert_eq!(
            registrar.parts.cem_variables,
            [(
                "emfc",
                "emfc_sitting".to_owned(),
                "1 while sitting".to_owned()
            )]
        );
    }
}

impl CemVariablesRegistrar for PartRegistrar {
    fn register_cem_variable(&mut self, name: &str, explanation: &str) {
        let well_formed = name.bytes().next().is_some_and(|b| !b.is_ascii_digit())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !well_formed || self.parts.cem_variables.iter().any(|(_, n, _)| n == name) {
            self.refused.push(format!(
                "mod {}: malformed or duplicate custom entity model variable {name:?}",
                self.mod_id
            ));
            return;
        }
        self.parts
            .cem_variables
            .push((self.mod_id, name.to_owned(), explanation.to_owned()));
    }
}
