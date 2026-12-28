//! Mod-supplied repository sources. Discovery owns the metadata and retained
//! readers; selection and resource/data reloads use the ordinary pack paths.
use super::{Game, api_values::TryIntoEngine, mods::ModsState};
use horizon_assets::resource_source::{ResourceSource, stays_inside};
use horizon_client::{
    datapack::DataPack,
    pack_screen::{PackInfo, Source as ScreenSource, load_icon},
    packs::{self, Pack, Position, Source},
};
use mod_api::{
    ClientHost, HookId, Host, HostSide, PackFinderError, PackFinders, PackPosition,
    PackRegistration, PackSource, PackType, ServerHost,
};

#[cfg(test)]
mod tests;

struct Registry {
    kind: PackType,
    mods: ModsState,
    packs: Vec<Pack>,
}
impl Registry {
    fn new(kind: PackType, mods: ModsState) -> Self {
        Self {
            kind,
            mods,
            packs: Vec::new(),
        }
    }
}
impl PackFinders for Registry {
    fn pack_type(&self) -> PackType {
        self.kind
    }
    fn add_pack_finders(&mut self, entry: PackRegistration) -> Result<(), PackFinderError> {
        if entry.pack_type != self.kind {
            return Ok(());
        }
        let location = &entry.location;
        if !stays_inside(location.path()) {
            return Err(PackFinderError::InvalidPath);
        }
        let id = format!("mod/{location}");
        if self.packs.iter().any(|pack| pack.id == id) {
            return Err(PackFinderError::Duplicate);
        }
        let package = self.package_of(location.namespace())?;
        let source = if package.is_dir() {
            ResourceSource::directory(package.clone())
        } else {
            // One snapshot, checked as the package's own checks check it and mounted from the same
            // bytes: the path may hold a package written since discovery, and the lenient view a
            // second open would check and this exact one can list different entries.
            let zip = horizon_assets::zip::Zip::open_exact(&package)
                .map_err(|_| PackFinderError::MissingPackage)?;
            let validated = horizon_mod_package::Package::read_stream(zip.reader())
                .map_err(|_| PackFinderError::MissingPackage)?;
            // A file put in the package's place must not front another mod's namespace.
            if validated.manifest.id != location.namespace() {
                return Err(PackFinderError::MissingPackage);
            }
            ResourceSource::opened_archive(zip)
        };
        let source = source
            .subdirectory(location.path())
            .map_err(|_| PackFinderError::InvalidPath)?;
        self.push(id, entry, source)
    }
    fn add_config_pack_finders(&mut self, entry: PackRegistration) -> Result<(), PackFinderError> {
        if entry.pack_type != self.kind {
            return Ok(());
        }
        let location = &entry.location;
        if !location.path().is_empty() && !stays_inside(location.path()) {
            return Err(PackFinderError::InvalidPath);
        }
        let id = format!("mod_config/{location}");
        if self.packs.iter().any(|pack| pack.id == id) {
            return Err(PackFinderError::Duplicate);
        }
        self.package_of(location.namespace())?;
        let dir = Game::native_config_dir()
            .map(|config| config.join(location.namespace()).join(location.path()))
            .map_err(|_| PackFinderError::InvalidPath)?;
        std::fs::create_dir_all(&dir).map_err(|_| PackFinderError::InvalidPath)?;
        if !dir.join("pack.mcmeta").is_file() {
            let format = self.format()?;
            let description = entry.title.clone().try_into_engine(&())?.plain();
            let meta = serde_json::json!({"pack": {
                "description": description,
                "min_format": [format.0, format.1],
                "max_format": [format.0, format.1],
            }});
            std::fs::write(dir.join("pack.mcmeta"), meta.to_string())
                .map_err(|_| PackFinderError::InvalidPath)?;
        }
        let source = ResourceSource::directory(dir);
        self.push(id, entry, source)
    }
    fn add_data_pack_folder(&mut self, folder: &str) -> Result<(), PackFinderError> {
        if self.kind != PackType::ServerData {
            return Ok(());
        }
        if !stays_inside(folder) {
            return Err(PackFinderError::InvalidPath);
        }
        let dir = Game::native_config_dir()
            .ok()
            .and_then(|config| Some(config.parent()?.join(folder)))
            .ok_or(PackFinderError::InvalidPath)?;
        std::fs::create_dir_all(&dir).map_err(|_| PackFinderError::InvalidPath)?;
        for mut pack in packs::folder(&dir, self.format()?) {
            pack.selection = Some(PackInfo {
                id: pack.id.clone(),
                title: pack.title.clone(),
                description: pack.raw_description.clone(),
                description_style: pack.description_style.clone(),
                source: ScreenSource::World,
                compat: pack.compatibility,
                icon: pack.icon_png().as_deref().and_then(load_icon),
                required: false,
                position: Position::Top,
                fixed: false,
                hidden: false,
                default_enabled: true,
            });
            // `PackRepository.discoverAvailable`: a later source's pack takes the id.
            self.packs.retain(|other| other.id != pack.id);
            self.packs.push(pack);
        }
        Ok(())
    }
    fn add_resource_pack_folder(&mut self, folder: &str) -> Result<(), PackFinderError> {
        if self.kind != PackType::ClientResources {
            return Ok(());
        }
        if !stays_inside(folder) {
            return Err(PackFinderError::InvalidPath);
        }
        if folder == "resourcepacks" {
            return Err(PackFinderError::Duplicate);
        }
        let game = Game::native_config_dir()
            .ok()
            .and_then(|config| Some(config.parent()?.to_path_buf()))
            .ok_or(PackFinderError::InvalidPath)?;
        let nested = folder.strip_prefix("resourcepacks/");
        for mut pack in packs::folder(&game.join(folder), self.format()?) {
            let name = pack.id.strip_prefix("file/").unwrap_or(&pack.id).to_owned();
            if let Some(nested) = nested {
                pack.id = format!("file/{nested}/{name}");
            } else if game.join("resourcepacks").join(&name).exists() {
                continue;
            }
            self.packs.retain(|other| other.id != pack.id);
            self.packs.push(pack);
        }
        Ok(())
    }
}
impl Registry {
    /// The package of the loaded mod `namespace`.
    fn package_of(&self, namespace: &str) -> Result<std::path::PathBuf, PackFinderError> {
        self.mods
            .native
            .packages()
            .iter()
            .map(|package| (package.manifest.id.as_str(), &package.path))
            .chain(
                self.mods
                    .selected
                    .iter()
                    .map(|package| (package.package.manifest.id.as_str(), &package.path)),
            )
            .find(|(id, _)| *id == namespace)
            .map(|(_, path)| path.clone())
            .ok_or(PackFinderError::MissingPackage)
    }
    fn format(&self) -> Result<(i64, i64), PackFinderError> {
        match self.kind {
            PackType::ClientResources => Ok(horizon_core::version::RESOURCE_PACK_FORMAT),
            PackType::ServerData => Ok(horizon_core::version::DATA_PACK_FORMAT),
            _ => Err(PackFinderError::InvalidMetadata),
        }
    }
    /// Adds the pack `id` read from `source` as `entry` describes it.
    fn push(
        &mut self,
        id: String,
        entry: PackRegistration,
        source: ResourceSource,
    ) -> Result<(), PackFinderError> {
        let format = self.format()?;
        let title = entry.title.try_into_engine(&())?;
        let mut pack = packs::pack_for(id, title, Source::Opened(source), format)
            .ok_or(PackFinderError::InvalidMetadata)?;
        pack.selection = Some(PackInfo {
            id: pack.id.clone(),
            title: pack.title.clone(),
            description: pack.raw_description.clone(),
            description_style: pack.description_style.clone(),
            source: match entry.source {
                PackSource::BuiltIn => ScreenSource::BuiltIn,
                PackSource::Feature => ScreenSource::Feature,
                _ => return Err(PackFinderError::InvalidMetadata),
            },
            compat: pack.compatibility,
            icon: pack.icon_png().as_deref().and_then(load_icon),
            required: entry.always_active,
            position: match entry.position {
                PackPosition::Top => Position::Top,
                PackPosition::Bottom => Position::Bottom,
                _ => return Err(PackFinderError::InvalidMetadata),
            },
            fixed: false,
            hidden: entry.hidden,
            default_enabled: entry.default_enabled,
        });
        self.packs.push(pack);
        Ok(())
    }
}

/// A repository may be discovered before Game exists. As with startup reload
/// listeners, registration has no world reads; only the supplied builder and the mod's own files
/// (its settings may say which packs to add) are live.
struct DiscoveryHost;
impl Host for DiscoveryHost {}
mod_api::impl_host_areas!(DiscoveryHost, except(config));
impl mod_api::prelude::ConfigHost for DiscoveryHost {
    fn config_files(&self) -> &'static dyn mod_api::ConfigFiles {
        Game::config_files()
    }
}
impl ClientHost for DiscoveryHost {}
mod_api::impl_client_host_areas!(DiscoveryHost);
impl ServerHost for DiscoveryHost {}
mod_api::impl_server_host_areas!(DiscoveryHost);

pub(super) fn discover(kind: PackType, mods: &ModsState) -> Vec<Pack> {
    if !mod_api::__private::listened(HookId::AddPackFinders) {
        return Vec::new();
    }
    let mut registry = Registry::new(kind, mods.clone());
    let mut host = DiscoveryHost;
    let host = match kind {
        PackType::ClientResources => HostSide::Client(&mut host),
        PackType::ServerData => HostSide::Server(&mut host),
        _ => return Vec::new(),
    };
    mod_api::dispatch_add_pack_finders(host, &mut registry);
    registry.packs
}

pub(super) fn data_packs(mods: &ModsState) -> Vec<std::sync::Arc<DataPack>> {
    discover(PackType::ServerData, mods)
        .into_iter()
        .filter_map(|pack| {
            let source = (pack.source.open())
                .inspect_err(|e| log::warn!("Failed to open pack {}: {e}", pack.id))
                .ok()?;
            let mut data = DataPack::with_overlays(pack.id, source)?;
            data.selection = pack.selection;
            Some(std::sync::Arc::new(data))
        })
        .collect()
}

/// The same repository is used by commands, content loading and world generation.
pub(super) fn data_repository(
    world: &std::path::Path,
    resources: &std::path::Path,
    additional: &[std::sync::Arc<DataPack>],
) -> Vec<DataPack> {
    let mut packs = horizon_client::datapack::discover_with_features(world, resources);
    // `PackRepository.discoverAvailable`: a later source's pack takes the id.
    packs.retain(|pack| !additional.iter().any(|other| other.id == pack.id));
    packs.extend(additional.iter().map(|pack| (**pack).clone()));
    packs.into_iter().map(DataPack::with_mod_files).collect()
}

impl Game<'_> {
    pub(super) fn discover_mod_packs(&mut self, kind: PackType) -> Vec<Pack> {
        if !mod_api::__private::listened(HookId::AddPackFinders) {
            return Vec::new();
        }
        let mut registry = Registry::new(kind, self.mods.clone());
        self.native_add_pack_finders(&mut registry);
        registry.packs
    }
}
