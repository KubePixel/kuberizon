//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use std::path::PathBuf;

/// The client host's methods of the `resource_packs` area, implemented by the game and reached through [`crate::ClientHost`].
#[horizon_mod_api_macros::host_area]
pub trait ResourcePacksClientHost {
    /// Side: client.
    /// Loads the client's resources again before the next frame, as F3+T does
    /// (`Minecraft.reloadResourcePacks`): after a mod wrote a pack's file or changed what
    /// `resource_pack_file` answers. Asked for while the Resource Packs screen is up, it waits for
    /// the screen to close, and is one reload with the screen's own; during another reload it
    /// follows that one. `client_resources_reloaded` tells when it is done. False, with nothing
    /// asked, for a splitscreen guest and on a server.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn reload_resource_packs(&self) -> bool;
    /// Side: client.
    /// The ids of the player's selected resource packs, the lowest first, as options.txt has them
    /// (`PackRepository.getSelectedIds` without the packs a server put on top): `file/<name>` for
    /// one of `resourcepacks/`. While the Resource Packs screen is up, the selection it shows.
    /// Empty on a server.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn selected_resource_packs(&self) -> Vec<String>;
    /// Side: client.
    /// Selects the resource packs `ids`, the lowest first, before the next frame
    /// (`PackRepository.setSelected`): an id no pack has is left out and a required pack stays in.
    /// `resourcepacks/` is read again first, so a pack written just now can be named. A changed
    /// selection is saved and loaded; the same one does nothing, and a pack whose files changed
    /// under its old name takes `reload_resource_packs`. While the Resource Packs screen is up, it
    /// shows the new selection and applies it when it closes. False, with nothing asked, for a
    /// splitscreen guest and on a server.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn set_selected_resource_packs(&self, ids: &[String]) -> bool;
    /// Side: client.
    /// The folder of the pack screen that is up (`PackSelectionScreen.packDir`), where a pack put
    /// down shows in its list: `resourcepacks/` for Resource Packs, the new world's temporary
    /// folder for Create World's Data Packs. None with no pack screen up.
    ///
    /// Not on wasm: a path in the game's file system, which a wasm mod has none of.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn pack_screen_dir(&self) -> Option<PathBuf>;
}
