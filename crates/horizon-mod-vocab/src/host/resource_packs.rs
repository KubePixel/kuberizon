//! Host method declarations; access defaults and game forwarders are generated.
#![allow(unused_variables)]
use crate::PackScreenPack;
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
    /// The ids of every resource pack the player can select, selected or not
    /// (`PackRepository.getAvailableIds`): those of `resourcepacks/`, the game's own optional ones,
    /// the ones mods bring and a server's, without `vanilla`. The folder is read for it, so call
    /// it when something changed, not each frame. Empty on a server.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn available_resource_packs(&self) -> Vec<String>;
    /// Side: client.
    /// The bytes of file `path` of resource pack `pack`, selected or not, as the pack ships it
    /// (`PackResources.getRootResource`, `getResource`): `pack.mcmeta`, `options.json` or
    /// `assets/<namespace>/<path>` from its root, the copy of an active overlay first. `pack` is an
    /// id of [`available_resource_packs`](Self::available_resource_packs). None for a pack or a
    /// file that is not there, a path that leaves the pack and a file above
    /// [`MAX_RESOURCE_BYTES`](crate::MAX_RESOURCE_BYTES). The packs are the ones last listed (that
    /// call, or the Resource Packs screen); each file is opened to be read: keep what you read.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn resource_pack_bytes(&self, pack: &str, path: &str) -> Option<Vec<u8>>;
    /// Side: client.
    /// The folder of the pack screen that is up (`PackSelectionScreen.packDir`), where a pack put
    /// down shows in its list: `resourcepacks/` for Resource Packs, the new world's temporary
    /// folder for Create World's Data Packs. None with no pack screen up.
    ///
    /// Not on wasm: a path in the game's file system, which a wasm mod has none of.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn pack_screen_dir(&self) -> Option<PathBuf>;
    /// Side: client.
    /// The packs of the pack screen that is up, Resource Packs or Create World's Data Packs,
    /// selected or not (`PackSelectionScreen.repository`). A mod's own screen opened in its place
    /// (`screen_opening`) reads the same. The folder is read for it, so call it when something
    /// changed, not each frame. Empty with no pack screen up.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn pack_screen_packs(&self) -> Vec<PackScreenPack>;
    /// Side: client.
    /// The ids selected on the pack screen that is up, the lowest first. Empty with none up.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn pack_screen_selection(&self) -> Vec<String>;
    /// Side: client.
    /// Selects the packs `ids`, the lowest first, on the pack screen that is up: an id it has no
    /// pack for is left out and a required pack stays in. Applied when the screen closes, as the
    /// player's own choice there. False, with nothing changed, with no pack screen up.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn set_pack_screen_selection(&mut self, ids: &[String]) -> bool;
    /// Side: client.
    /// Applies what the Resource Packs screen that is up has selected and leaves it up: the
    /// selection is saved and the resources load again from the next frame on, once however often
    /// it is asked. Nothing loads for the selection already applied, and closing the screen does
    /// not load it again. False on any other screen: Create World reads its data packs again only
    /// when Data Packs closes.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn apply_pack_screen_selection(&mut self) -> bool;
    /// Side: client.
    /// As `resource_pack_bytes`, for a pack of the pack screen that is up: a data pack on Create
    /// World's Data Packs. Of `vanilla` it has the icon only (`pack.png`). The packs are the ones
    /// last listed by `pack_screen_packs`.
    #[access(ClientSetup)]
    #[default_on_unavailable]
    fn pack_screen_bytes(&self, pack: &str, path: &str) -> Option<Vec<u8>>;
}
