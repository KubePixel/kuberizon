# Config files and settings

A mod keeps its options in one of two ways:

| | Config files | Settings |
| --- | --- | --- |
| Lives in | The game's `config/` folder (on a server, `serverconfig/` per world) | `horizon-mods/.horizon-mod-data/<mod id>/`, one file per key |
| Edited by | The player, in a text editor | The player, on the mod's page in **Options > Mods** |
| You declare it with | `Hooks::register_configs` | `Registrar::register_setting` |
| You read it in | `config_loading` and `config_reloading` | `Host::setting` and the typed `setting_*` reads |
| NeoForge counterpart | `ModContainer.registerConfig`, `ModConfigEvent` | `ModConfigSpec` entries on the config screen |

## Config files

Config files sit in the game's shared `config/` folder, beside `options.txt` (beside `server.properties` on a
dedicated server), as Fabric and NeoForge mods' do. Your mod picks its own names: a folder `config/<mod id>/`, or
files `config/<mod id>.<ext>`, `config/<mod id>-<rest>`, `config/<mod id>_<digits>.<ext>` (libraryferret's
`<mod id>_1.properties`) and `config/<mod id><digits>.<ext>` (`fallingleaves2.json`); refused while a mod with
the id `<mod id>_<digits>` or `<mod id><digits>` is installed. The id may be written with `-` for `_`
(`animated-mojang-logo.json` is `animated_mojang_logo`'s) and in any case (`MouseTweaks.cfg`).

1. In `register_configs`, push each file with its kind (`Client`, `Common` or `Server`) and the default text to
   write when the file is missing. Push all of them every time: each game reads only its own kinds.
2. The game reads each file and calls `config_loading` with the mod id, the file and its text, which your mod
   parses (TOML by convention). Every mod hears every config, so check the mod id.
3. When the file changes on disk, `config_reloading` brings the new text. The game checks modification times once a
   second; a save with the same text, a removed file or an unreadable one fires nothing and keeps the last text.
4. A `Server` config is per world: it loads before `server_about_to_start` from the world's `serverconfig/`, and
   `config_unloading` drops it after `server_stopping`. `Client` and `Common` configs load once and stay until the
   game quits.
5. A file your mod corrected (a value out of range, a key missing) goes back with `host.save_config(&event.config,
   &text)`: to the world's `serverconfig/` copy when the game read that one, else to `config/`, as NeoForge's
   `ModConfig.save` does, from `config_loading` itself too. The next look at the file hands the new text to
   `config_reloading`.

These hooks run in the Config [load phase](../concepts/load-phases.md): settings reads and config files are
available (`save_config` too), world handles and transactions are not. A file outside `config/`, or one already registered, is
skipped. You register only your own configs: one naming another mod's id is dropped, as is a change to a config
another mod pushed. The game reads and writes your config files as the `ConfigFiles` service below does: a symbolic
link on the path, or a file over 4 MiB, is not read.

For files the hooks don't manage, `Host::config_files()` gives your mod its own files in `config/`. Paths retain
the ownership spelling above, such as `<mod id>/extra.toml`. The id part ignores ASCII case, so a mod `mousetweaks`
may keep a Java mod's `MouseTweaks.cfg`. The service is bound to the mod whose hook or Part
is running; you cannot reach another mod's files.

## Bulk data

Keep map tiles, waypoints, seeds and exports out of settings and config files:

- `Host::data_files()` is available on both sides, rooted at `<game directory>/horizon-mod-data/<mod id>/`.
  A client-only mod can key its own subfolders by server or save and dimension.
- `ServerHost::world_data_files()` is server-only, rooted at `<world>/horizon-mod-data/<mod id>/`.
  Its contents are copied, deleted and backed up with the save. Without a current world it refuses calls with
  `ConfigFileError::NoWorld`; a client has no world-folder service.
- `ServerHost::world_saved_data_read(name)` and `world_saved_data_write(name, &data)` keep an NBT compound in
  `<world>/data/<name>.dat`, gzipped as vanilla's `SavedData` (`{data, DataVersion}`), where a Fabric or NeoForge
  mod's saved data lives: a world that mod saved reads as it wrote it. `name` must start with your mod id
  (`underlays` for `underlay`). A write goes to disk at the call; call it from a save hook.
- A mod that wrote its own file with `NbtIo.writeCompressed` keeps its keys at the root: `world_saved_data_read`
  returns the whole root when it has no `data` compound, and `world_saved_data_write_raw(name, &root)` writes that
  layout (no `data`, no `DataVersion`), so the original mod still reads the file.

Both use the same `ConfigFiles`, `ConfigPath`, `ConfigEntry` and `ConfigFileError` types as config files, on native
and wasm. Bulk paths are relative to your implicit mod root: `tiles/overworld/0.bin`, not
`<mod id>/tiles/overworld/0.bin`. The game never scans bulk data as settings or config.

`read`, `write` and `stat` operate on checked `/`-separated paths; traversal (`..`), backslashes and symbolic links
are refused. Writes replace the whole file atomically, never exposing partial contents. Horizon's own per-file
limits are `DATA_FILE_MAX` (64 MiB) for both bulk areas and `CONFIG_FILE_MAX` (4 MiB) for config files.
Oversized files and unavailable operations return typed errors, rather than partially writing.

Walk a folder with `list(&folder, after, limit)`: start with `after = None`, then pass the last returned entry's
name as the exclusive cursor. Names are lexicographically ordered; each page has at most `limit` entries.
`limit` must be between 1 and `CONFIG_LIST_MAX` (1024), or the call returns `ConfigFileError::InvalidPage`.
Use `ConfigPath::root()` to list your own root, and stop when a page is empty.

## Settings

Register each setting from `Hooks::register` with `Registrar::register_setting(SettingSpec { … })`: a key
(`a-z`, `0-9`, `_`, `-` and `.`, not starting with `.`), translation keys for its label and tooltip, and its kind
with the default. A setting the spec check refuses, or a key you registered already, comes back as the error.
Settings are client settings and appear on your mod's page in **Options > Mods**, opened from its **Config**
button.

- Read a setting with `host.setting(mod_id, key)` or a typed read. Typed reads are cached per data folder and key.
- `host.set_setting(mod_id, key, value)` keeps a value. A successful write updates the cache; a failed one leaves
  it. This write does not fire `setting_changed`.
- When the player edits a setting, the value is kept first, then `setting_changed` tells your mod alone.

A mod reads and writes only its own settings: another mod's id, or a key its owner never registered, reads
`None` and writes nothing.

The settings folder is settings only, not bulk storage: ordinary files there are read as setting keys and
subfolders or unsafe entries still warn during snapshots. Use the bulk services above instead; their files are
not included in settings snapshots.
