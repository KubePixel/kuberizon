//! The `mod_screen_file_dropped` hook: declarations the mod API generator reads (see `hooks/mod.rs`).

pub trait Hooks {
    /// The player dropped a file from the desktop on `mod_id`'s own screen (`Screen.onFilesDrop`),
    /// over the title screen too: `name` is the file's name with its ending and `data` what is in it.
    /// Only that mod hears it. Several files dropped together come one by one. A folder, a file over
    /// 16 MiB and one that does not read are left out. The mod never sees where the file is. Files
    /// come from anywhere, so check them. Client-side.
    #[hook(
        side = "client",
        contract = "listen",
        owner = "mod_id",
        neoforge = "none (vanilla Screen.onFilesDrop)"
    )]
    fn mod_screen_file_dropped();
}
