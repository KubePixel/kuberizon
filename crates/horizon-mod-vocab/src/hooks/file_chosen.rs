//! The `file_chosen` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The player is done with the file dialog `mod_id` opened with `ClientHost::choose_file`.
    /// `request` is that call's own number. `name` is the file's name with its ending, None when the
    /// player canceled or `failed`. `data` is what is in a file opened to read. `failed` says that the
    /// file could not be read or written, or is over 16 MiB. Only that mod hears it, and never where
    /// the file is. A file to read comes from anywhere, so check it. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        owner = "mod_id",
        neoforge = "none (org.lwjgl.util.tinyfd.TinyFileDialogs)"
    )]
    fn file_chosen();
}
