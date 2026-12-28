//! Discoverable packs supplied by mods, separately from individual resource files
//! and reload listeners (`AddPackFindersEvent`).
use crate::{Identifier, Text};

/// The largest resource [`ResourcesHost::resource`](crate::prelude::ResourcesHost::resource)
/// returns, in bytes. A larger winning file reads as `None` rather than as a
/// truncated or unbounded value.
pub const MAX_RESOURCE_BYTES: u64 = 64 * 1024 * 1024;

/// Which repository is being discovered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PackType {
    /// Client assets selected in Resource Packs.
    ClientResources,
    /// Server data selected for a world or with `/datapack`.
    ServerData,
}

/// How a pack is labelled in the selection screen. Feature packs also appear
/// among the world's experiments when their metadata declares feature flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PackSource {
    /// A pack supplied by a mod, labelled as built in.
    BuiltIn,
    /// An optional experiment described by its `pack.mcmeta` feature flags.
    Feature,
    /// A pack the player added (vanilla's `PackSource.DEFAULT`). Reported by
    /// [`ResourcesHost::resource_pack`](crate::prelude::ResourcesHost::resource_pack) only;
    /// a pack registration refuses it.
    Default,
    /// A world's own data pack, under its `datapacks` folder (`PackSource.WORLD`).
    /// Reported only, as `Default`.
    World,
    /// A pack a server sent (`PackSource.SERVER`). Reported only, as `Default`.
    Server,
}

/// Where an always-active pack enters a selection that does not already name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PackPosition {
    /// Above other packs, giving its resources higher priority.
    Top,
    /// Below other packs, giving its resources lower priority.
    Bottom,
}

/// A pack bundled with a mod. `location` names the mod and a directory beneath
/// its package root, e.g. `example:assets/example/resourcepacks/high_contrast`. That directory must
/// contain `pack.mcmeta`. Packages may be folders or archives; discovery and
/// reload read the same logical directory without extracting it.
///
/// The repository id is `mod/<location>`. Optional packs remain unselected until
/// the player selects them, unless `default_enabled` starts them on. Always-active packs cannot be disabled; `position`
/// determines their default priority (later resource layers win).
#[derive(Clone, Debug)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub struct PackRegistration {
    /// Mod id and logical directory beneath that mod's package root.
    pub location: Identifier,
    /// The kind of repository this pack contributes to.
    pub pack_type: PackType,
    /// The pack screen's title; use a translated component for visible text.
    pub title: Text,
    /// The pack's source label and experiment classification.
    pub source: PackSource,
    /// Require this pack in every selection, preventing it from being disabled.
    pub always_active: bool,
    /// The default insertion position of an always-active pack.
    pub position: PackPosition,
    /// Keep the pack out of the pack screens (Resource Packs, Data Packs, Experiments), for an
    /// implementation detail players should not see or toggle. A selected hidden pack still loads;
    /// `/datapack` still lists it.
    pub hidden: bool,
    /// Start on and stay the player's to turn off (Fabric's
    /// `PackActivationType.DEFAULT_ENABLED`): a resource pack is selected the first time this game
    /// folder sees it, a data pack in every world that has not turned it off. `always_active`
    /// wins over it.
    pub default_enabled: bool,
}
impl PackRegistration {
    /// An optional built-in pack, offered at the top of the selection.
    pub fn new(location: Identifier, pack_type: PackType, title: Text) -> Self {
        Self {
            location,
            pack_type,
            title,
            source: PackSource::BuiltIn,
            always_active: false,
            position: PackPosition::Top,
            hidden: false,
            default_enabled: false,
        }
    }
}

/// A registration that the repository could not accept. No partial pack is added.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PackFinderError {
    /// The title failed component conversion; no pack was added.
    Text(crate::TextFormError),
    /// The requested directory is outside the package's logical root.
    InvalidPath,
    /// No loaded package matches the location's namespace, the file at its path cannot be opened,
    /// or that file fails the package's own checks: an entry they refuse, or a manifest naming
    /// another mod than the location does.
    MissingPackage,
    /// The directory does not contain readable pack metadata.
    InvalidMetadata,
    /// Another source already supplied the same repository id.
    Duplicate,
}
impl std::fmt::Display for PackFinderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(error) => error.fmt(f),
            Self::InvalidPath => f.write_str("the pack location leaves its package"),
            Self::MissingPackage => f.write_str("the pack's mod package is not loaded"),
            Self::InvalidMetadata => f.write_str("the pack metadata could not be read"),
            Self::Duplicate => f.write_str("the repository already contains this pack id"),
        }
    }
}
impl std::error::Error for PackFinderError {}

impl From<crate::TextFormError> for PackFinderError {
    fn from(error: crate::TextFormError) -> Self {
        Self::Text(error)
    }
}

/// The files of the pack an event such as `resource_pack_file` is about, read only when asked for.
pub trait PackFiles {
    /// The pack's own file at `path` from its root (`assets/minecraft/lang/en_us.json`,
    /// `pack.mcmeta`, a mod's own `options.json`), its bytes as the pack ships them: no mod's
    /// `replace` or `hide` shows here. A file one of the pack's active overlays has comes from
    /// the overlay, as the game reads it. None when the pack has no such file.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    /// The paths of the pack's own files that start with `prefix` (`assets/minecraft/textures/`),
    /// from its root, sorted, as the pack ships them: a file one of its active overlays has is
    /// listed under the name the game reads it by. Empty for a prefix that leaves the pack.
    fn list(&self, prefix: &str) -> Vec<String>;
}

/// The typed builder handed to `add_pack_finders`, rebuilt for each discovery.
/// Registration performs no resource reload and does not select optional packs.
pub trait PackFinders {
    /// The kind of repository currently being discovered.
    fn pack_type(&self) -> PackType;
    /// Add a bundled pack to this repository. A registration for the other pack
    /// type is ignored, allowing one hook implementation to describe both kinds.
    /// Refuses an invalid title with [`PackFinderError::Text`], including components
    /// deeper than 512 nodes; a refusal leaves the repository unchanged.
    fn add_pack_finders(&mut self, pack: PackRegistration) -> Result<(), PackFinderError>;
    /// As `add_pack_finders`, but the pack is a folder of the mod's own config folder,
    /// `config/<mod id>/<location path>` in the game folder (an empty path is the config folder
    /// itself), read from disk at every reload, as Fragmentum's "Fragmentum Layer"
    /// (`config/fragmentum/`, required, at the top) is. The folder is made when missing, and a
    /// `pack.mcmeta` in it (the title as its description, the current format) when it has none. Its
    /// files are any a data or resource pack holds (functions and structures too). Refused with
    /// [`PackFinderError::InvalidPath`] for a path leaving that folder, with
    /// [`PackFinderError::MissingPackage`] when the location's namespace isn't a loaded mod.
    fn add_config_pack_finders(&mut self, pack: PackRegistration) -> Result<(), PackFinderError>;
    /// Every data pack in folder `folder` of the game folder (`datapacks`), folders and zips, as
    /// vanilla's `FolderRepositorySource` with `PackSource.WORLD` finds a world's own: each is
    /// `file/<name>` in every world and in Create World's Data Packs, listed by `/datapack` and on
    /// until the player turns it off. One of a world's own `datapacks` folder with the same name
    /// gives way to it. The folder is made when missing, read again at every `/reload`, and only
    /// what has a `pack.mcmeta` in it is opened. Ignored for client resources, so one hook can
    /// serve both kinds. Refused with [`PackFinderError::InvalidPath`] for a path leaving the game
    /// folder.
    fn add_data_pack_folder(&mut self, folder: &str) -> Result<(), PackFinderError>;
    /// Every resource pack in folder `folder` of the game folder, folders and zips, as another
    /// `FolderRepositorySource` finds them. One under `resourcepacks/` gives its packs' ids their
    /// path there, `file/<folder>/<name>` for `resourcepacks/<folder>`: call it once for each
    /// folder that is no pack itself, as it looks into none. The packs of any other folder are
    /// `file/<name>`, and one of `resourcepacks/` with that name is kept in its place. Read again
    /// each time the packs are listed; a missing folder has none. Ignored for server data. Refused
    /// with [`PackFinderError::InvalidPath`] for a path leaving the game folder, and with
    /// [`PackFinderError::Duplicate`] for `resourcepacks` itself, which the game lists.
    fn add_resource_pack_folder(&mut self, folder: &str) -> Result<(), PackFinderError>;
}

/// Whether a pack's formats include the game's (`PackCompatibility`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
#[derive(horizon_mod_api_macros::Wire)]
pub enum PackCompatibility {
    /// Made for this version.
    Compatible,
    /// Made for an older version.
    TooOld,
    /// Made for a newer version.
    TooNew,
    /// Its metadata names no format the game can read.
    Unknown,
}

/// A pack as the pack screen that is up offers it (`PackSelectionModel.Entry`), from
/// [`pack_screen_packs`](crate::prelude::ResourcePacksClientHost::pack_screen_packs).
#[derive(Clone, Debug)]
// exhaustive: the game builds it with a literal; mods only read it
#[derive(horizon_mod_api_macros::Wire)]
pub struct PackScreenPack {
    /// The pack's id: `file/<name>`, `vanilla`, `mod/<location>`...
    pub id: String,
    /// The name its row shows.
    pub title: Text,
    /// Its `pack.mcmeta` description, without the source the row adds.
    pub description: Text,
    /// Where it comes from.
    pub source: PackSource,
    /// Whether it is made for this version.
    pub compatibility: PackCompatibility,
    /// It can't be taken out of the selection.
    pub required: bool,
    /// Where it enters the selection.
    pub position: PackPosition,
    /// It can't be moved.
    pub fixed: bool,
    /// The stock screen leaves it out of its lists.
    pub hidden: bool,
}
