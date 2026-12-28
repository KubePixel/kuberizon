# Data files

A mod has one top-level `data/` tree and one `assets/` tree, with the same namespace and
content checks as a content mod. They are normal pack resources, not a second native-only data folder.
[Server data reload listeners](https://gitlab.com/horizon-rust/horizon/-/blob/main/crates/horizon-mod-vocab/src/hooks/notes.rs#L2009) register through
`Hooks::add_server_reload_listeners`. Their `ServerReloadContext` lists namespaced IDs and reads the
winning bytes from selected datapacks and the mod's own `data/`. Parse once in prepare and publish in
apply, not on the tick. Server listener applies run before `data_pack_files`. A later refusal
keeps the old engine tables and Parts, but cannot undo effects of listeners or hooks that already
ran. Contributions share a list, so a failed file cannot be attributed to a particular mod.
The original pack trees remain separate from the launcher's code-only horizon-mixins input.

Client-side asset reads use [client asset reload listeners](https://gitlab.com/horizon-rust/horizon/-/blob/main/crates/horizon-mod-vocab/src/hooks/notes.rs#L2103); server
listeners cannot read `assets/`. Packaged assets also participate in the game's normal resource
packs.

Outside a listener, `host.resource(pack_type, &identifier)` reads one file from the selected
stack: `PackType::ServerData` takes `mymod:machines/furnace.json` from `data/`, and
`PackType::ClientResources` takes `mymod:models/block/furnace.json` from `assets/`. As with
`ResourceManager.getResource`, the highest selected pack that supplies the file wins; filters,
a world's datapacks and a mod's own root data all apply. The answer is the winning bytes, or
`None` for a missing, unreadable or over-64-MiB file. Use a reload listener for a whole folder
or for parsing at reload time; a single read does not reload packs. Directory-pack
symlinks follow vanilla pack behavior: linked resource files are read through the pack.
`host.resource_stack(pack_type, &identifier)` reads every selected pack's copy of it, the lowest first and each with its
pack's id, for a file the packs add to instead of replacing.

## Embedded data

Generate code-only tables as Rust source before packaging and include them under `src/`.
The launcher refuses mod build scripts with `E_NATIVE_BUILD_SCRIPT`. Embedded tables do not
participate in resource reloads.

## Package contents

A native bundle accepts the manifest, optional icon, root `Cargo.toml`, `Cargo.lock` and `build.rs`,
`.rs` and `.toml` files under `src/`, `assets/` and `data/`, and root text files (`README*`, `LICENSE*`,
`LICENCE*`, `COPYING*`, `NOTICE*`). Source and resource size limits are checked separately;
any other file causes the archive to be refused ([the manifest](../../reference/manifest.md)).

Although the archive accepts `build.rs`, a native build refuses it unless you disable it with
`build = false` in Cargo's `[package]` table and remove build dependencies.

A native `.hmod` carries both source and content: the launcher compiles the source, and the game
loads the package's `assets/` and `data/`. [Wasm packages](../wasm-mods.md) carry executable
`mod.wasm` bytes declared in `[wasm]`. All package kinds take their identity from `horizon-mod.toml`.

A pack players fill themselves, kept in your config folder, is `event.packs.add_config_pack_finders(pack)` in
`add_pack_finders`: `config/<mod id>/<location path>` joins the repository like a bundled pack (set `always_active`
and `position = PackPosition::Top` for a layer above the world's packs), is read from disk at every `/reload` or
resource reload, holds any file a pack holds, and gets a `pack.mcmeta` written into it when it has none.

`event.packs.add_data_pack_folder("datapacks")` offers every data pack in that folder of the game folder to every world,
folders and zips, as if each world had them in its own `datapacks`: `file/<name>`, on until turned off.
`event.packs.add_resource_pack_folder("resourcepacks/pvp")` offers the resource packs of a folder in the same way, for
the player to select: `file/pvp/<name>` under `resourcepacks/`, `file/<name>` elsewhere. It does not look into folders.

A pack that starts on and that the player can still turn off sets `default_enabled` instead of `always_active`: the
game turns it on the first time it sees it, and a player who turns it off keeps it off.

`resource_pack_file` is asked for each `assets/` file of each selected client resource pack on every resource load
(`pack` its id, `path` the file): set `hide` and that pack lacks the file, so the copy below shows; set `replace` and
the pack has those bytes instead, so a mod can filter and rewrite a pack by its options.
`event.files.read(path)` reads any file of that pack as it ships it, from its root (`event.files.read(event.path)` is the
file asked about): the options file the pack brings, or another file to put in this one's place. Nothing is read
before you ask.
`pack_added_files` gives a pack files it lacks: push `(path, bytes)` to `event.added`, after looking through the pack
with `event.files.list(prefix)`.

`data_pack_file` is the same question for the `data/` files of a world's data packs, and `pack_added_files` is asked
for those too (`event.pack_type`). The repository is read more than once as a world opens, so answer the same for the
same options.

`model_element_bounds` lets in the packs' block and item models whose elements reach past vanilla's -16 to 32: widen
`event.min` and `event.max`. It is asked at the start of every resource load.

A button on a pack's row of the Resource Packs screen is `pack_button`: answer `Some(tooltip)` for the packs
(`event.pack`) you have something to show for. A press tells `pack_button_pressed` the pack, then your mod's own
screen opens over the list, as for a `ScreenButton`. `pack_button_icon` gives it a picture of yours instead of the stock
one: a GUI sprite of 16 x 16 pixels, and one named `<sprite>_highlighted` for when the pointer is on it.

`host.reload_resource_packs()` loads the client's resources again, for a change in what `resource_pack_file` answers or
in a pack's files. `host.selected_resource_packs()` is the player's selection, the lowest pack first, and
`host.set_selected_resource_packs(&ids)` changes it, after reading `resourcepacks/` again. Both act before the next
frame, or when the Resource Packs screen closes; `client_resources_reloaded` tells you when it is done.
`host.available_resource_packs()` lists every pack there is to select, and `host.resource_pack_bytes(pack, path)` reads a
file of any of them, a built-in, a mod's or a server's too: its `pack.mcmeta`, or an options file of yours at its root.
`host.pack_screen_dir()` is the folder of the pack screen that is up, for a native mod that puts a pack in it.
To put your own screen in place of Resource Packs or Create World's Data Packs, see
[Your own pack screen](../client/screens.md#your-own-pack-screen).
