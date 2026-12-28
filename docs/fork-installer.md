# The KubePixel fork's offline installer and server edition

How to build, sign, install, update and uninstall a release of the KubePixel fork
([github.com/KubePixel/kuberizon](https://github.com/KubePixel/kuberizon)) on Windows x64. It is an **unofficial fork**:
the launcher's windows and the installer call it "KubeRizon (unofficial Horizon fork)" and never "Horizon Launcher" or the
official project. Upstream builds are unchanged: they keep reading `horizon-rust/horizon` and trust Horizon's own
release key.

## What a release holds

`python tools/package_fork_release.py --tag v0.1.0-kubepixel.1` writes, under `E:\Horizon\release\<tag>\`:

| File | What |
| --- | --- |
| `horizon-windows-x64.zip` | The game build `horizon-server update` and the launcher install: `horizon-client.exe` (the `horizon-game` build, without Horizon's hosted parts: no shop, cosmetics or telemetry service), `horizon-ctl`, `horizon-prepare`, `horizon-server`, `horizon-wasm-std.wasm`, our compiled `exporters/`, DXC, licences |
| `horizon-kubepixel-setup.exe` | The offline installer: the fork's launcher with the signed game release appended |
| `horizon-kubepixel-server-windows-x64.zip` | `install.ps1` and the same signed game release, for a dedicated server |
| `SHA256SUMS`, `SHA256SUMS.sig` | The three files' checksums, signed for the tag with the fork's key |
| `RELEASE.md` | Title, notes and the files to upload (written, not published) |

**Not included, ever: Mojang's files** (no game jar, no assets, no resources, no sounds). The launcher prepares the
resources on the player's PC from their own Minecraft 26.3 (`horizon-prepare`), and a server owner does the same
(`horizon-prepare --prepare --server-jar PATH`, docs/server.md). The packaging step imports the builder's own jars
into the checkout's ignored `.local/` only to compile and link-check Horizon's exporter classes; only those classes
(`exporters/`) ship.

The native-mod SDK is a separate release, `sdk-<commit>`, built from the same commit as the game
([The native-mod SDK](#the-native-mod-sdk)): the launcher's native-mod builds say the SDK is unavailable until it is published.

## Fork configuration

`packaging/fork/kubepixel.env` holds three build-time values, exported by the packaging script into the builds and
read with `option_env!` (`crates/horizon-release-sign`):

- `HORIZON_FORK_REPO`: the release repository (`KubePixel/kuberizon`). The launcher (`backend::REPO`), `horizon-server
  update` and the signed-download checks all use it; unset, they use `horizon-rust/horizon`.
- `HORIZON_FORK_NAME`: the name windows show.
- `HORIZON_FORK_RELEASE_KEYS`: the trusted public keys, base64 Ed25519, comma-separated. A fork build trusts these
  for its own repository and nothing else; an upstream build trusts `release-keys.txt` only.

A fork launcher installs beside an upstream launcher: its own folder (`Horizon Launcher (KubePixel fork)`), shortcut,
Apps & features entry and registry keys (`HorizonLauncherKubePixel`, `Software\Horizon\LauncherKubePixel`). Both use
the same `horizon-launcher` data folder, and an uninstall asks every running `horizon-launcher.exe` to quit, so close
the other launcher first.

## The signing key

The release key is an Ed25519 key. The **private** half lives only in `E:\Horizon\keys\kubepixel-release.key`
(base64 PKCS#8, outside every repository; never commit, print or share it). Back it up somewhere private: a release
signed with another key is refused by every install that was built with this one.

Making a key (the private key goes to a file through a pipe and is never shown):

```sh
cargo run -q -p horizon-release-sign -- keygen --public-out E:/Horizon/keys/new.pub > E:/Horizon/keys/new.key
```

Signing follows upstream's scheme (docs/release-flow.md, "Signed checksums"): `SHA256SUMS.sig` has one base64
signature per line over `horizon release <tag>\n` followed by `SHA256SUMS`. The packaging script signs; this checks
a finished folder the way a launcher does:

```sh
horizon-release-sign verify --tag v0.1.0-kubepixel.1 --key <public key> E:/Horizon/release/v0.1.0-kubepixel.1
```

**Rotating the key.** Make the new key, put both public keys in `HORIZON_FORK_RELEASE_KEYS` (comma-separated), build
and publish releases with the new private key, and keep the old public key until every install has updated to a
build that lists the new one (`horizon-server update` and the launcher refuse a release the build's keys did not
sign, so a build can only move to a key it already lists: ship a release signed by the OLD key whose build lists
both, then switch). Remove the old public key from the next build.

## Building a release

Needs the toolchain `tools/ci/rust-version` names, Python 3 with `cryptography`, Java 25 and the builder's own
Minecraft 26.3 (for the exporter classes). From the repository root, with everything committed (`xtask package`
archives `HEAD`):

```sh
python tools/package_fork_release.py --tag v0.1.0-kubepixel.1 \
    --minecraft-dir "C:\Users\<you>\AppData\Roaming\horizon-launcher\minecraft"
```

It builds the game, `horizon-ctl`, `horizon-prepare` and `horizon-server` (release profile, static C runtime,
`HORIZON_VERSION` = the tag without `v`), compiles the exporters (`horizon-prepare compile-exporters`, which needs a
prepared checkout: run `horizon-prepare --prepare --minecraft-dir ... --server-jar ... --root .` once first),
packages the game with `xtask package`, signs, builds the fork launcher, appends the release to it, writes the server
edition and `RELEASE.md`. `--skip-build` reuses the programs already built.

**Tags.** The launcher and `horizon-server update` read only game tags that start with `v` and a digit
(`backend::is_game_tag`), so the fork's tags are `v0.1.0-kubepixel.1`, not `kubepixel-v0.1.0`. A pre-release suffix
orders before the plain `v0.1.0`; a later fork release is `v0.1.0-kubepixel.2` or `v0.1.1`.

## The native-mod SDK

Native mods (`.hmod` files made by `horizon-mod-porter package`, or any `horizon-mod.toml` project) are built by the
launcher against the prebuilt SDK of the game's exact commit. Windows x64 uses the launcher's own toolchain, Rust
`tools/ci/rust-version` for `x86_64-pc-windows-gnu`, so the SDK is built with it too (`x86_64-pc-windows-gnu` is the
target in its file names).

```sh
horizon-launcher rust install        # once: downloads rust/<rust>-x86_64-pc-windows-gnu (bin/, mingw64/) into the launcher's build dir
python tools/package_fork_release.py --tag v0.1.0-kubepixel.1 --sdk-only \
    --sdk-toolchain <launcher build dir>\rust\1.99.1-x86_64-pc-windows-gnu
```

Without `--sdk-only` the same command builds the release above and then the SDK; `--no-sdk` skips it, `--sdk-folder`
reuses a finished `python tools/prebuilt_game.py build FOLDER`, `--sdk-out` picks the output folder (default
`<out>\sdk-<commit>`), `--sdk-target-dir` the cargo target. It needs a clean checkout at the commit the game was
built from (the SDK is the build of HEAD) and takes about 35 minutes.
The script runs `prebuilt_game.py build`, `pack`, `gather`, `sdk_api_source.py build` and `archive`,
`prebuilt_game.py index` and `validate-release --only x86_64-pc-windows-gnu` (the publish job's checks for this one
target), then signs `SHA256SUMS` for the tag `sdk-<commit>` (not the game's tag) with the fork's key. The folder holds
`runtime-`, `api-` and `engine-x86_64-pc-windows-gnu.tar.xz`, `api-source.tar.xz`, `build-data.tar.xz`, `surface.json`,
`sdk.json`, `SHA256SUMS` and `SHA256SUMS.sig`. The launcher downloads only the slices a build needs.

Publish it as its own GitHub release, tag `sdk-<commit>` (the commit's full lowercase SHA), **pre-release, not latest**
(`horizon-server update` asks for `releases/latest`), with every file of that folder. Upstream's Linux and macOS
legs are not built, so a fork SDK lists only the Windows x64 client slices: a build for another platform says the SDK
is unavailable. A fork build reads SDK releases from its own repository
(`https://github.com/KubePixel/kuberizon/releases/download/sdk-<commit>/`) and trusts the fork's key for them.

Offline or before publishing, `HORIZON_SDK_BASE=<folder>` makes the launcher read `<folder>\sdk-<commit>\` instead of
GitHub, with the same signature check.

## Installing `.hmod` mods

A ported mod is one `.hmod` file. With the fork launcher installed and an instance on the matching game build:

```sh
horizon-launcher native-build path\to\mod.hmod --instance <name> --trust-native-code
```

The launcher fetches the SDK of the instance's commit (checking `SHA256SUMS.sig` with the fork's key), builds the mod
into a game executable and makes the instance play it. `--trust-native-code` is required: native mods run with the
player's rights. The mod's `[native]` pin must be the game's commit (`horizon-mod-porter package CRATE --pin COMMIT`).

## The offline installer

`horizon-kubepixel-setup.exe` is one file: the launcher, then a ZIP (`release.json`, the game archive, its
`SHA256SUMS` and `SHA256SUMS.sig`, stored), then the ZIP's length and the marker `HZNOFFL1`
(`launcher/src/offline_payload.rs`). Windows ignores bytes after an executable's sections, so the same file is a
working launcher.

One self-extracting exe was chosen over a zip with a setup beside it because it is the single file people download
and double-click, it needs no extractor and no network, and it reuses the launcher's own setup mode. The cost is its
size (the game build is about 170 MB, compressing to roughly 80 MB).

Setup (`launcher/src/installer.rs`) is the launcher's per-user setup, unchanged in what it touches, plus one step:
it checks the payload's signature with the keys built into the launcher (the same check as a download:
`horizon_release_sign::signed_digest`), unpacks the game into the launcher's versions exactly as an online install
does, and records it as a normal version of the fork. The installed launcher is a copy without the payload.

- Window: run `horizon-kubepixel-setup.exe` and follow the pages.
- Silent: `horizon-kubepixel-setup.exe setup --quiet [--dir <folder>] [--desktop-shortcut]`.
- It writes: `%LOCALAPPDATA%\Programs\Horizon Launcher (KubePixel fork)\horizon-launcher.exe`, a Start menu shortcut
  (and a desktop one if asked), `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\HorizonLauncherKubePixel`
  and `HKCU\Software\Horizon\LauncherKubePixel`, and the game version `v0.1.0-kubepixel.1` in the launcher's data
  folder (`%APPDATA%\horizon-launcher\versions`). No administrator rights. It is not code signed, so SmartScreen
  warns about an unknown publisher.
- Uninstall: Apps & features, or `horizon-launcher.exe uninstall [--quiet] [--remove-data]` from the install folder.
  The launcher's data folder (with the installed game versions) goes only with `--remove-data`.

After setup the version shows in **Versions** as an ordinary signed release and plays as a client. The first play
prepares the resources from the player's own Minecraft, as upstream does. It also runs as a dedicated server from
the launcher's server page or `horizon-server`.

## The server edition

`horizon-kubepixel-server-windows-x64.zip` holds `install.ps1` (`packaging/fork/install-server.ps1`), `release.json`,
the game archive and its signed sums. `.\install.ps1 [-Dir <folder>]` verifies the archive against `SHA256SUMS` and,
when OpenSSL 3 is found (Git for Windows has it), the signature against the fork's embedded key, then installs
upstream's layout: `<Dir>\releases\<tag>`, `<Dir>\current`, `<Dir>\bin\horizon-server.cmd` and `horizon-prepare.cmd`
on the user's PATH, prepared game files kept in `<Dir>\game-files`. Default `<Dir>` is `%LOCALAPPDATA%\HorizonKubePixel`.
Nothing is downloaded. Then prepare the game files from your own Minecraft (`horizon-prepare --prepare --server-jar`),
`horizon-server init` and `horizon-server start` (docs/server.md). A Linux server edition is not built: it needs a
Linux build.

## Updating

- Server: `horizon-server update` reads the fork's `releases/latest` and installs only what the fork's key signed.
- Launcher: the Versions page lists the fork's releases and installs a newer game build (signed, over the network).
  The launcher itself has no fork releases to update from yet: a new launcher comes with a new setup exe.

## Publishing (not done by any script)

Nothing is published or pushed by the tooling. To publish: create a GitHub release for the tag as the repository's
**latest** (not a pre-release) with the title and notes of `RELEASE.md` and upload the files it lists: the three
archives, `SHA256SUMS` and `SHA256SUMS.sig`. The tag must point at the commit the release was built from.
