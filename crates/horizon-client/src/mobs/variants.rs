//! The mob variant registries (`wolf_variant`, `cat_variant`, ... and the `*_sound_variant`s) of
//! the world being played: the game's, the mods' and the enabled data packs'.
//!
//! A mob keeps its variant as a number. The game's own variants have the fixed ones of
//! [`super::finalize::variant_index`]; those the world adds follow them, in registry order. Only
//! entries that are not the game's own are kept here, so a world without any costs one flag.
use super::{Species, finalize::SpawnRegistries};
use crate::datapack::{DataPack, vanilla_registry_files};
use horizon_core::identifier::registry_order;
use horizon_world::conditions::LoadConditions;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// The species whose variants are registry entries: the registry, its sound variants' registry,
/// and how many variants of its own the game has.
const SPECIES: [(Species, &str, Option<&str>, u8); 7] = [
    (Species::Pig, "pig_variant", Some("pig_sound_variant"), 3),
    (Species::Cow, "cow_variant", Some("cow_sound_variant"), 3),
    (
        Species::Chicken,
        "chicken_variant",
        Some("chicken_sound_variant"),
        3,
    ),
    (Species::Cat, "cat_variant", Some("cat_sound_variant"), 11),
    (Species::Wolf, "wolf_variant", Some("wolf_sound_variant"), 9),
    (Species::Frog, "frog_variant", None, 3),
    (Species::ZombieNautilus, "zombie_nautilus_variant", None, 2),
];

/// A variant's `model` (`ModelType`): the climate's own body, where the species has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Model {
    #[default]
    Normal,
    Warm,
    Cold,
}
/// What a variant that is not the game's own looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Its registry id, without the `minecraft` namespace.
    pub id: &'static str,
    pub model: Model,
    /// Texture names, of the adult and the baby. Only a wolf's differ by mood: wild, tame, angry.
    adult: [&'static str; 3],
    baby: [&'static str; 3],
}
impl Look {
    /// The texture of a baby or an adult; `mood` is 1 for a tame wolf and 2 for an angry one.
    pub fn texture(&self, baby: bool, mood: usize) -> &'static str {
        if baby {
            self.baby[mood]
        } else {
            self.adult[mood]
        }
    }
    /// `WolfVariant.DIRECT_CODEC` and the others': None when a texture is missing.
    fn read(species: Species, id: &str, json: &Value) -> Option<Self> {
        let texture = |v: &Value| v.as_str().map(short);
        let moods = |v: &Value| {
            Some([
                texture(&v["wild"])?,
                texture(&v["tame"])?,
                texture(&v["angry"])?,
            ])
        };
        let (adult, baby) = if species == Species::Wolf {
            (moods(&json["assets"])?, moods(&json["baby_assets"])?)
        } else {
            let adult = texture(&json["asset_id"])?;
            let baby = match species {
                Species::Frog | Species::ZombieNautilus => adult,
                _ => texture(&json["baby_asset_id"])?,
            };
            ([adult; 3], [baby; 3])
        };
        Some(Self {
            id: short(id),
            model: match json["model"].as_str() {
                Some("warm") => Model::Warm,
                Some("cold") => Model::Cold,
                _ => Model::Normal,
            },
            adult,
            baby,
        })
    }
}
/// The sounds of a sound variant that is not the game's own.
struct Voice {
    /// `adult_sounds` and `baby_sounds`, by the key without `_sound`.
    adult: HashMap<String, &'static str>,
    baby: HashMap<String, &'static str>,
}
impl Voice {
    fn read(json: &Value) -> Option<Self> {
        let set = |v: &Value| -> Option<HashMap<String, &'static str>> {
            let sound = |(key, sound): (&String, &Value)| {
                let id = sound.as_str().or_else(|| sound["sound_id"].as_str())?;
                Some((key.strip_suffix("_sound")?.to_owned(), short(id)))
            };
            v.as_object()?.iter().map(sound).collect()
        };
        // A cow has one set.
        let adult = json.get("adult_sounds").unwrap_or(json);
        let baby = json.get("baby_sounds").unwrap_or(adult);
        Some(Self {
            adult: set(adult)?,
            baby: set(baby)?,
        })
    }
}
#[derive(Default)]
struct Table {
    /// By species and variant number.
    looks: HashMap<(Species, u8), Look>,
    /// The sound variants of a species that has other ones than the game's, in registry order.
    voices: HashMap<Species, (Vec<&'static str>, HashMap<&'static str, Voice>)>,
}

/// Whether [`TABLE`] has anything.
static ADDED: AtomicBool = AtomicBool::new(false);
static TABLE: RwLock<Option<Arc<Table>>> = RwLock::new(None);
/// What `finalizeSpawn` selects from in the open world.
static REGISTRIES: RwLock<Option<Arc<SpawnRegistries>>> = RwLock::new(None);

fn table() -> Option<Arc<Table>> {
    if !ADDED.load(Ordering::Acquire) {
        return None;
    }
    TABLE.read().unwrap_or_else(|e| e.into_inner()).clone()
}
/// `id` without the `minecraft` namespace, kept for good: a world names a few dozen of them.
fn short(id: &str) -> &'static str {
    static NAMES: RwLock<Option<std::collections::HashSet<&'static str>>> = RwLock::new(None);
    let id = id.strip_prefix("minecraft:").unwrap_or(id);
    let mut names = NAMES.write().unwrap_or_else(|e| e.into_inner());
    let names = names.get_or_insert_default();
    if let Some(name) = names.get(id) {
        return name;
    }
    let name: &'static str = Box::leak(id.into());
    names.insert(name);
    name
}

/// `files` gives a registry's entries that are not the game's own, and all its ids.
fn build(files: impl Fn(&str) -> (BTreeMap<String, Value>, Vec<String>)) -> Table {
    let mut out = Table::default();
    for (species, variants, sounds, own) in SPECIES {
        let (changed, mut ids) = files(variants);
        ids.sort_by(|a, b| registry_order(a, b));
        let mut next = own;
        for id in &ids {
            let Some(json) = changed.get(id) else {
                continue;
            };
            let Some(look) = Look::read(species, id, json) else {
                log::warn!("Horizon: bad {variants} {id}");
                continue;
            };
            let index = match super::finalize::own_variant_index(species, look.id) {
                Some(index) => index,
                None if next == u8::MAX => {
                    // shortcut: 255 variants per species, a wider `Extra::variant` for more.
                    log::warn!("Horizon: too many {variants}, {id} is left out");
                    continue;
                }
                None => {
                    next += 1;
                    next - 1
                }
            };
            out.looks.insert((species, index), look);
        }
        let Some(sounds) = sounds else { continue };
        let (changed, mut ids) = files(sounds);
        if changed.is_empty() {
            continue;
        }
        ids.sort_by(|a, b| registry_order(a, b));
        let voices = changed.iter().filter_map(|(id, json)| {
            let voice = Voice::read(json);
            if voice.is_none() {
                log::warn!("Horizon: bad {sounds} {id}");
            }
            Some((short(id), voice?))
        });
        let voices: HashMap<_, _> = voices.collect();
        ids.retain(|id| !changed.contains_key(id) || voices.contains_key(short(id)));
        out.voices
            .insert(species, (ids.iter().map(|id| short(id)).collect(), voices));
    }
    out
}
fn install(table: Table) {
    let added = !table.looks.is_empty() || !table.voices.is_empty();
    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(table));
    ADDED.store(added, Ordering::Release);
}

/// The variant registries of the world being opened: the entries of `packs`, lowest priority
/// first (the game's and the mods', then the world's enabled ones), in place of the last world's.
/// `changes` are the mods' files alone.
pub fn install_registries(
    packs: &[&DataPack],
    changes: &horizon_assets::resource_source::ResourceSource,
    conditions: &LoadConditions,
) -> Arc<SpawnRegistries> {
    install(build(|kind| {
        let all = vanilla_registry_files(packs, kind, conditions);
        let own = vanilla_registry_files(&packs[..packs.len().min(1)], kind, conditions);
        let ids = all.keys().cloned().collect();
        let changed = all.into_iter().filter(|(id, json)| {
            let game = id.strip_prefix("minecraft:").is_some_and(|path| {
                !changes.contains(&format!("data/minecraft/{kind}/{path}.json"))
            });
            !game || own.get(id) != Some(json)
        });
        (changed.collect(), ids)
    }));
    let registries = Arc::new(SpawnRegistries::from_packs(packs, conditions));
    *REGISTRIES.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(&registries));
    registries
}
/// The variants a server's registries give with data: the ones this game does not know.
pub fn install_remote(registries: &horizon_protocol::registry::Dynamic) {
    install(build(|kind| {
        let entries = registries.registries.get(&format!("minecraft:{kind}"));
        let entries = entries.map_or(&[][..], |list| list);
        let changed = entries.iter().filter_map(|(id, data)| {
            let json = crate::scoreboard::tag_to_json(data.as_ref()?);
            Some((id.clone(), json))
        });
        let ids = entries.iter().map(|(id, _)| id.clone()).collect();
        (changed.collect(), ids)
    }));
}
/// The open world's registries for `finalizeSpawn`, None before the first world.
pub fn world_registries() -> Option<Arc<SpawnRegistries>> {
    REGISTRIES.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// How the variant `index` looks when it is not the game's own.
pub fn look(species: Species, index: u8) -> Option<Look> {
    table()?.looks.get(&(species, index)).copied()
}
/// The number of a variant the world adds, by its id.
pub(super) fn added_index(species: Species, id: &str) -> Option<u8> {
    let table = table()?;
    let mut looks = table.looks.iter();
    looks
        .find(|((s, _), look)| *s == species && look.id == id)
        .map(|((_, index), _)| *index)
}
/// The sound variants of a species in registry order, when the world has other ones than the game.
pub(super) fn sound_names(species: Species) -> Option<Vec<&'static str>> {
    Some(table()?.voices.get(&species)?.0.clone())
}
/// The sound of a sound variant that is not the game's own.
pub(super) fn sound(species: Species, name: &str, baby: bool, kind: &str) -> Option<&'static str> {
    let table = table()?;
    let voice = table.voices.get(&species)?.1.get(name)?;
    let set = if baby { &voice.baby } else { &voice.adult };
    set.get(kind).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The game's variants keep their numbers, a replaced one gets its new look, and the added
    /// ones follow in registry order (by path, then namespace).
    #[test]
    fn added_variants_follow_the_games_and_a_replaced_one_changes_its_look() {
        let wolf = |name: &str| {
            let set = |baby: &str| {
                json!({"wild": format!("{name}{baby}"), "tame": format!("{name}_tame{baby}"),
                       "angry": format!("{name}_angry{baby}")})
            };
            json!({"assets": set(""), "baby_assets": set("_baby"), "spawn_conditions": []})
        };
        let table = build(|kind| {
            let files = match kind {
                "wolf_variant" => vec![
                    ("b:dusk", wolf("b:entity/wolf/dusk")),
                    ("a:dusk", wolf("a:entity/wolf/dusk")),
                    ("a:broken", json!({"assets": {}})),
                    ("minecraft:ashen", wolf("minecraft:entity/wolf/new")),
                ],
                "cow_variant" => vec![(
                    "a:moss",
                    json!({"asset_id": "a:entity/moss", "baby_asset_id": "a:entity/moss_baby",
                           "model": "cold"}),
                )],
                "cat_sound_variant" => vec![(
                    "a:loud",
                    json!({"adult_sounds": {"purr_sound": "a:cat.purr"},
                           "baby_sounds": {"purr_sound": {"sound_id": "minecraft:entity.baby_cat.purr"}}}),
                )],
                _ => Vec::new(),
            };
            let changed: BTreeMap<_, _> = files
                .into_iter()
                .map(|(id, v)| (id.to_owned(), v))
                .collect();
            let mut ids: Vec<_> = changed.keys().cloned().collect();
            if kind == "cat_sound_variant" {
                ids.extend(["minecraft:royal", "minecraft:classic"].map(str::to_owned));
            }
            (changed, ids)
        });
        let id = |species, index| table.looks.get(&(species, index)).map(|look| look.id);
        assert_eq!(id(Species::Wolf, 4), Some("ashen"));
        assert_eq!(id(Species::Wolf, 9), Some("a:dusk"));
        assert_eq!(id(Species::Wolf, 10), Some("b:dusk"));
        assert_eq!(table.looks.len(), 4);
        let ashen = table.looks[&(Species::Wolf, 4)];
        assert_eq!(ashen.texture(false, 2), "entity/wolf/new_angry");
        assert_eq!(ashen.texture(true, 1), "entity/wolf/new_tame_baby");
        let moss = table.looks[&(Species::Cow, 3)];
        assert_eq!((moss.id, moss.model), ("a:moss", Model::Cold));
        assert_eq!(moss.texture(true, 0), "a:entity/moss_baby");
        let (names, voices) = &table.voices[&Species::Cat];
        assert_eq!(names, &["classic", "a:loud", "royal"]);
        assert_eq!(voices["a:loud"].adult["purr"], "a:cat.purr");
        assert_eq!(voices["a:loud"].baby["purr"], "entity.baby_cat.purr");
    }
}
