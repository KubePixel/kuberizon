//! The `entity_load_data` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// An entity is about to load in `dimension` from a saved record (`Entity.load`, before
    /// `readAdditionalSaveData`), one read from disk or a `/summon`'s: `kind` is its type
    /// (`minecraft:experience_orb`) and `nbt` the whole record with every key it was given, those
    /// of a mod's Java original too, and its riders nested under `Passengers`. Change it and the
    /// entity loads as the changed record; a key taken out is not saved again. To carry such a key
    /// over to this mod's own data, write it as an attachment is saved: `horizon:attachments`, the
    /// namespace, the name, then `{value: <compound>}`. An entity that a portal brings from
    /// another level may be asked about again there. Not asked for players. Server-side; asked
    /// only while a mod listens.
    #[hook(
        side = "server",
        contract = "listen",
        neoforge = "none (vanilla Entity.load; NeoForge adds no event)"
    )]
    fn entity_load_data(dimension: &str, kind: &str, nbt: &mut Compound);
}
