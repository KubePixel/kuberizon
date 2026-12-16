//! The `config_screen` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// Mod `mod_id`'s config screen of its own, NeoForge's `IConfigScreenFactory` extension
    /// point (Fabric's Mod Menu `getModConfigScreenFactory`). Client side; only mod `mod_id` is
    /// asked. With `open == false` when Options > Mods lists the mods (at start and after a
    /// reload): set `provides` and the list's Config button is on for you. With `open == true`
    /// when the player pressed it (`provides` starts set): set your state so your screen shows
    /// your config, or clear `provides` to open nothing; the game then opens your own screen over
    /// the Mods list, as `mod_screen_open` does (`ClientHost::mod_screen` names you; draw it and
    /// take its input in the screen hooks), in a world and over the title alike, and Escape comes
    /// back to the list. A mod with both registered settings and a screen opens its screen.
    #[hook(
        side = "client",
        contract = "listen",
        owner = "mod_id",
        neoforge = "IConfigScreenFactory (ModContainer.registerExtensionPoint)"
    )]
    fn config_screen();
}
