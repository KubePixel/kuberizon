#!/usr/bin/env python3
"""Builds and lays out a fork release for Windows x64 (docs/fork-installer.md), locally, signed with the fork's key.

    python tools/package_fork_release.py --tag v0.1.0-kubepixel.1 [--skip-build] [--minecraft-dir DIR] [--no-sdk]

Under <out>/<tag>/ (default E:\\Horizon\\release\\<tag>) it writes exactly what the launcher and `horizon-server
update` install, plus the offline installer and the server edition:

    horizon-windows-x64.zip                        the game build: horizon-client, horizon-ctl, horizon-prepare,
                                                   horizon-server, the wasm library, our compiled exporters, licences
    horizon-kubepixel-setup.exe                    the launcher with the signed game release appended (offline setup)
    horizon-kubepixel-server-windows-x64.zip       install.ps1 and the same signed game release (dedicated servers)
    SHA256SUMS, SHA256SUMS.sig                     the three files above, signed for <tag> with the fork's key
    RELEASE.md                                     title, notes and the list of files to upload

It also builds the native-mod SDK of HEAD for Windows x64 (`x86_64-pc-windows-gnu`, the launcher's toolchain) into
<out>/sdk-<commit>/, the assets of a separate `sdk-<commit>` release, signed for `sdk-<commit>` with the same key
(the launcher fetches only the slices a build needs: sdk.json, SHA256SUMS(.sig), runtime, api, engine, ...). The build
takes about half an hour; --no-sdk skips it, --sdk-folder reuses a finished `prebuilt_game.py build` folder.

No Mojang file goes in: the player's launcher (or `horizon-prepare`) prepares the resources from their own
Minecraft. `compile-exporters` imports the builder's own jars into the checkout's ignored `.local/` only to compile
and link-check Horizon's exporter classes; only those classes (exporters/) ship, never the jars.

The private key is read from --key (default E:\\Horizon\\keys\\kubepixel-release.key, base64 PKCS#8 as
`horizon-release-sign keygen` writes it) and never printed. Nothing is published or pushed.
"""
import argparse
import base64
import hashlib
import json
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONFIG = ROOT / "packaging/fork/kubepixel.env"
GAME_ASSET = "horizon-windows-x64.zip"
GAME_DIR = "horizon-windows-x64"
SETUP = "horizon-kubepixel-setup.exe"
SERVER = "horizon-kubepixel-server-windows-x64.zip"
MAGIC = b"HZNOFFL1"  # launcher/src/offline_payload.rs
PROGRAMS = ("horizon-client", "horizon-ctl", "horizon-prepare", "horizon-server")


def load_config() -> dict:
    config = {}
    for line in CONFIG.read_text(encoding="utf8").splitlines():
        line = line.strip()
        if line and not line.startswith("#") and "=" in line:
            name, value = line.split("=", 1)
            config[name.strip()] = value.strip()
    for name in ("HORIZON_FORK_REPO", "HORIZON_FORK_NAME", "HORIZON_FORK_RELEASE_KEYS"):
        if not config.get(name):
            sys.exit(f"{CONFIG}: {name} is not set")
    return config


def run(command, cwd=ROOT, env=None, check=True):
    print("+", " ".join(str(c) for c in command), flush=True)
    return subprocess.run([str(c) for c in command], cwd=cwd, env=env, check=check)


def rustflags(*flags: str) -> dict:
    """The build's rustc flags. They write the builder's home folder (and so their account name) as `~`: cargo's
    registry and the toolchain live there, and every panic message carries its source path."""
    return {"CARGO_ENCODED_RUSTFLAGS": "\x1f".join([*flags, f"--remap-path-prefix={Path.home()}=~"])}


def refuse_home_paths(files) -> None:
    home = str(Path.home()).lower()
    needles = [home.encode(), home.replace("\\", "/").encode()]
    for file in files:
        data = file.read_bytes().lower()
        if any(needle in data for needle in needles):
            sys.exit(f"{file}: holds the builder's home folder; not packaging it")


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for block in iter(lambda: file.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def sign(key_file: Path, message: bytes) -> str:
    """One base64 Ed25519 signature line (the key is read from its file, never printed)."""
    der = base64.b64decode(key_file.read_text().strip())
    try:
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
    except ImportError:
        sys.exit("signing needs the `cryptography` package (pip install cryptography)")
    # PKCS#8 v1 (RFC 8410): the 32-byte seed is the document's tail.
    return base64.b64encode(Ed25519PrivateKey.from_private_bytes(der[-32:]).sign(message)).decode()


def sums_text(files) -> str:
    return "".join(f"{sha256(f)}  {f.name}\n" for f in files)


def write_signed(folder: Path, tag: str, files, key_file: Path) -> None:
    """SHA256SUMS for `files` and SHA256SUMS.sig, one signature over "horizon release <tag>\\n" + SHA256SUMS."""
    sums = sums_text(files)
    (folder / "SHA256SUMS").write_bytes(sums.encode())
    message = f"horizon release {tag}\n".encode() + sums.encode()
    (folder / "SHA256SUMS.sig").write_text(sign(key_file, message) + "\n")


def build_game(tag: str, config: dict, target: Path, jobs: str) -> Path:
    env = {**os.environ, **config, "HORIZON_VERSION": tag[1:], "CARGO_TARGET_DIR": str(target),
           "CARGO_BUILD_JOBS": jobs, **rustflags("-Ctarget-feature=+crt-static")}
    # horizon-game is the game without Horizon's own hosted parts (horizon-official: shop, cosmetics, telemetry).
    run(["cargo", "build", "--release", "--locked", "-p", "horizon-game", "--bin", "horizon-client",
         "-p", "horizon-client-lib", "--bin", "horizon-ctl", "-p", "horizon-prepare", "--bin", "horizon-prepare",
         "-p", "horizon-server", "--bin", "horizon-server"], env=env)
    return target / "release"


def exporters(release: Path, minecraft_dir: str | None, config: dict) -> None:
    """The compiled exporter bundle xtask package takes from <repo>/exporters (gitignored)."""
    if (ROOT / "exporters/manifest.json").is_file():
        print("exporters/ is already there")
        return
    command = [release / "horizon-prepare.exe", "compile-exporters", "--root", ROOT]
    if minecraft_dir:
        command += ["--minecraft-dir", minecraft_dir]
    out = subprocess.run([str(c) for c in command], cwd=ROOT, check=True, capture_output=True, text=True,
                         env={**os.environ, **config}).stdout
    bundle = Path(out.strip().splitlines()[-1])
    (ROOT / "exporters").mkdir(exist_ok=True)
    for name in ("server", "client", "manifest.json"):
        source = bundle / name
        (shutil.copytree if source.is_dir() else shutil.copy)(source, ROOT / "exporters" / name)


def stage_game(release: Path, folder: Path, config: dict, target: Path, wasm_std: Path | None) -> None:
    std = release / "horizon-wasm-std.wasm"
    if wasm_std:
        shutil.copy(wasm_std, std)
    elif not std.is_file():
        run(["cargo", "run", "--locked", "-p", "cargo-horizon-mod", "--", "wasm-std", std],
            env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    run(["cargo", "run", "--locked", "-p", "xtask", "--", "package", release / "horizon-client.exe", folder], env=env)
    # Microsoft's DXC (DirectX 12 on integrated GPUs), pinned and checksummed, as upstream's Windows build does.
    run([sys.executable, "tools/ci/fetch_dxc.py", folder])


def zip_tree(archive: Path, top: Path, name: str) -> None:
    archive.unlink(missing_ok=True)
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        for path in sorted(top.rglob("*")):
            if path.is_file():
                z.write(path, f"{name}/{path.relative_to(top).as_posix()}")


def payload_zip(path: Path, tag: str, folder: Path) -> None:
    """release.json, the game archive and its signed sums, stored (the game archive is compressed already)."""
    with zipfile.ZipFile(path, "w", zipfile.ZIP_STORED) as z:
        z.writestr("release.json", json.dumps({"tag": tag, "asset": GAME_ASSET}))
        for name in (GAME_ASSET, "SHA256SUMS", "SHA256SUMS.sig"):
            z.write(folder / name, name)


def build_launcher(tag: str, config: dict, target: Path, jobs: str) -> Path:
    env = {**os.environ, **config, "HORIZON_LAUNCHER_VERSION": tag[1:], "CARGO_TARGET_DIR": str(target),
           "CARGO_BUILD_JOBS": jobs, **rustflags()}
    run(["cargo", "build", "--release", "--locked"], cwd=ROOT / "launcher", env=env)
    return target / "release/horizon-launcher.exe"


def make_setup(launcher: Path, payload: Path, out: Path) -> None:
    data = payload.read_bytes()
    out.write_bytes(launcher.read_bytes() + data + len(data).to_bytes(8, "little") + MAGIC)


def make_server_edition(out: Path, tag: str, config: dict, folder: Path) -> None:
    top = "horizon-kubepixel-server-windows-x64"
    script = (ROOT / "packaging/fork/install-server.ps1").read_text(encoding="utf8")
    script = script.replace("@RELEASE_KEYS@", config["HORIZON_FORK_RELEASE_KEYS"])
    readme = (
        f"KubeRizon {tag}: dedicated server edition for Windows x64.\n\n"
        "UNOFFICIAL fork of Horizon (https://github.com/KubePixel/kuberizon); use is at your own risk.\n\n"
        "1. Unpack this archive, open PowerShell in the folder and run  .\\install.ps1\n"
        "   (offline: it installs the bundled, signed game release; no download, no admin rights).\n"
        "2. Prepare the game files from YOUR OWN Minecraft 26.3 (Java 25 and the game installed once by the\n"
        "   official launcher):  horizon-prepare --prepare --server-jar C:\\path\\to\\server.jar\n"
        "   No Mojang file is in this archive.\n"
        "3. mkdir my-server; cd my-server; horizon-server init; horizon-server start\n\n"
        "horizon-server update reads releases of the fork's repository and checks them with the fork's key.\n"
    )
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
        z.writestr(f"{top}/install.ps1", script.replace("\r\n", "\n"))
        z.writestr(f"{top}/README.txt", readme)
        z.writestr(f"{top}/release.json", json.dumps({"tag": tag, "asset": GAME_ASSET}))
        for name in (GAME_ASSET, "SHA256SUMS", "SHA256SUMS.sig"):
            z.write(folder / name, f"{top}/{name}")


def build_sdk(commit: str, config: dict, args, folder: Path) -> list[Path]:
    """The SDK release `sdk-<commit>` for Windows x64 into `folder`, signed: what tools/prebuilt_game.py does per leg
    (build, pack) and in the publish job (gather, api source, index, validate), for this one leg.

    It is built with the launcher's own toolchain folder (`rust/<rust>-x86_64-pc-windows-gnu` in the launcher's build
    dir: bin/ and mingw64/, which a native build downloads once): a downloaded SDK must match the launcher's compiler
    and host, and rustup's gnu toolchain has no `as`, so no dlltool that works."""
    toolchain = args.sdk_toolchain
    rust = (ROOT / "tools/ci/rust-version").read_text().strip()
    if not toolchain or not (toolchain / "bin/rustc.exe").is_file() or not (toolchain / "mingw64/bin/gcc.exe").is_file():
        sys.exit(f"--sdk-toolchain needs the launcher's rust/{rust}-x86_64-pc-windows-gnu folder (bin/rustc.exe and "
                 "mingw64/bin/gcc.exe): run one native build with the fork launcher and it is downloaded")
    env = {**os.environ, **config, "CARGO_TARGET_DIR": str(args.sdk_target_dir), "CARGO_BUILD_JOBS": args.jobs,
           "PATH": os.pathsep.join([str(toolchain / "bin"), str(toolchain / "mingw64/bin"), os.environ["PATH"]])}
    for name in ("RUSTUP_TOOLCHAIN", "RUSTUP_HOME"):
        env.pop(name, None)
    # The API source (it builds for wasm32 too, which the launcher's toolchain lacks) and the index are the publish job's,
    # made there with the plain rustup toolchain of the same Rust: no MinGW, no target in what they write.
    generic = {**os.environ, **config, "RUSTUP_TOOLCHAIN": rust, "CARGO_TARGET_DIR": str(args.sdk_target_dir),
               "CARGO_BUILD_JOBS": args.jobs}
    prebuilt = [sys.executable, "tools/prebuilt_game.py"]
    work = args.out / f".sdk-{commit}"
    built = args.sdk_folder or work / "win-client"
    if not args.sdk_folder:
        shutil.rmtree(work, ignore_errors=True)
        run([*prebuilt, "build", built], env=env)
    leg = work / "leg"
    shutil.rmtree(leg, ignore_errors=True)
    run([*prebuilt, "pack", built, leg / "windows"], env=env)
    shutil.rmtree(folder, ignore_errors=True)
    run([*prebuilt, "gather", leg, folder], env=env)
    source = work / "api-source"
    run([sys.executable, "tools/sdk_api_source.py", "build", source], env=generic)
    run([sys.executable, "tools/sdk_api_source.py", "archive", source, folder / "api-source.tar.xz"], env=generic)
    run([*prebuilt, "index", folder], env=generic)
    run([*prebuilt, "validate-release", folder, commit, "--only", "x86_64-pc-windows-gnu"], env=env)
    files = sorted(path for path in folder.iterdir() if path.is_file())
    write_signed(folder, f"sdk-{commit}", files, args.key)
    shutil.rmtree(work, ignore_errors=True)
    return files


def sdk_release(config: dict, args) -> None:
    commit = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, check=True, capture_output=True,
                            text=True).stdout.strip()
    folder = args.sdk_out or args.out / f"sdk-{commit}"
    build_sdk(commit, config, args, folder)
    print(f"\nsdk-{commit}: upload these files as their own release (tag sdk-{commit}, pre-release, not latest):")
    for path in sorted(folder.iterdir()):
        print(f"  {path.name} ({path.stat().st_size / 1e6:.1f} MB)")


def release_notes(folder: Path, tag: str, files) -> None:
    sums = (folder / "SHA256SUMS").read_text()
    uploads = "\n".join(f"- `{f.name}` ({f.stat().st_size / 1e6:.1f} MB)" for f in files)
    (folder / "RELEASE.md").write_text(
        f"""# Title

KubeRizon {tag}: offline installer and server edition for Windows x64

Tag: `{tag}` (the launcher and `horizon-server update` read only tags that start with `v` and a digit, so the fork
uses `v0.1.0-kubepixel.1` rather than `kubepixel-v0.1.0`). Publish it as the repository's latest release, not a
pre-release: `horizon-server update` asks GitHub for `releases/latest`.

# Notes

**An unofficial fork. Not the official Horizon project.** KubeRizon is the KubePixel fork of Horizon, Minecraft 26.3 in
Rust with a mod loader that answers the NeoForge public API. It is not made, endorsed or supported by the
Horizon project or by Mojang or Microsoft. Use it at your own risk: no warranty of any kind.

## Client: `horizon-kubepixel-setup.exe`

One file, installs offline (no download, no administrator rights). It installs the fork's launcher for your
account (Start menu, Apps & features, uninstall) and the bundled game build as a normal signed version, then
starts the launcher. It sits beside an upstream Horizon launcher without touching it (its own folder and entries).
On first play the launcher prepares the game's resources from your own Minecraft 26.3 (Java 25 is fetched or found
as the launcher does today). Windows may warn that the file is from an unknown publisher: it is not code signed.

## Server: `horizon-kubepixel-server-windows-x64.zip`

For a dedicated server only. Unpack it, run `install.ps1` in PowerShell (offline), prepare the game files from your
own Minecraft, then `horizon-server init` and `horizon-server start`. `horizon-server update` follows this
repository's releases and only accepts what the fork's key signed.

## Not included

No Mojang file: no game jar, no assets, no resources, no sounds. They are prepared on your own PC from your own
copy of Minecraft. The launcher and `horizon-prepare` do it, as upstream's do.

## Checking the download

Every file below is listed in `SHA256SUMS`, signed with the fork's release key (`SHA256SUMS.sig`; public key
`{load_config()["HORIZON_FORK_RELEASE_KEYS"]}`). The launcher, the setup and `horizon-server update` check it
themselves.

```
{sums}```

# Files to upload

{uploads}
""",
        encoding="utf8",
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--tag", required=True, help="the release tag, v<digit>... (e.g. v0.1.0-kubepixel.1)")
    parser.add_argument("--out", type=Path, default=Path(r"E:\Horizon\release"))
    parser.add_argument("--key", type=Path, default=Path(r"E:\Horizon\keys\kubepixel-release.key"))
    parser.add_argument("--target-dir", type=Path, default=Path("E:/Horizon/target-fork"))
    parser.add_argument("--launcher-target-dir", type=Path, default=Path("E:/Horizon/target-fork-launcher"))
    parser.add_argument("--skip-build", action="store_true", help="use the programs already in --target-dir")
    parser.add_argument("--minecraft-dir", help="the builder's own Minecraft folder, for compile-exporters")
    parser.add_argument("--wasm-std", type=Path, help="an existing horizon-wasm-std.wasm instead of building it")
    parser.add_argument("--sdk-toolchain", type=Path, help="the launcher's rust/<rust>-x86_64-pc-windows-gnu folder")
    parser.add_argument("--sdk-only", action="store_true", help="build and sign only the SDK release")
    parser.add_argument("--no-sdk", action="store_true", help="do not build the native-mod SDK release")
    parser.add_argument("--sdk-folder", type=Path, help="a finished `prebuilt_game.py build` folder (client, windows-gnu)")
    parser.add_argument("--sdk-out", type=Path, help="where the SDK assets go (default <out>/sdk-<commit>)")
    parser.add_argument("--sdk-target-dir", type=Path, default=Path("E:/Horizon/target-fork-sdk"))
    parser.add_argument("--jobs", default=os.environ.get("CARGO_BUILD_JOBS", "4"))
    args = parser.parse_args()
    tag = args.tag
    if not (tag.startswith("v") and tag[1:2].isdigit()):
        sys.exit(f"{tag}: the launcher installs only game tags that start with v and a digit")
    config = load_config()
    if not args.key.is_file():
        sys.exit(f"{args.key}: the fork's private release key is missing")
    if args.sdk_only:
        return sdk_release(config, args)
    folder = args.out / tag
    folder.mkdir(parents=True, exist_ok=True)

    release = args.target_dir / "release"
    if not args.skip_build:
        release = build_game(tag, config, args.target_dir, args.jobs)
    exporters(release, args.minecraft_dir, config)
    staged = args.out / f".stage-{tag}" / GAME_DIR
    shutil.rmtree(staged.parent, ignore_errors=True)
    stage_game(release, staged, config, args.target_dir, args.wasm_std)
    refuse_home_paths(path for path in staged.rglob("*") if path.is_file())
    zip_tree(folder / GAME_ASSET, staged, GAME_DIR)
    shutil.rmtree(staged.parent, ignore_errors=True)

    # The payload's own signed sums list the game archive alone; the release's list below adds the other two.
    write_signed(folder, tag, [folder / GAME_ASSET], args.key)
    payload = args.out / f".payload-{tag}.zip"
    payload_zip(payload, tag, folder)
    launcher = args.launcher_target_dir / "release/horizon-launcher.exe"
    if not args.skip_build:
        launcher = build_launcher(tag, config, args.launcher_target_dir, args.jobs)
    refuse_home_paths([launcher])
    make_setup(launcher, payload, folder / SETUP)
    make_server_edition(folder / SERVER, tag, config, folder)
    payload.unlink()

    files = [folder / GAME_ASSET, folder / SERVER, folder / SETUP]
    write_signed(folder, tag, files, args.key)
    release_notes(folder, tag, files + [folder / "SHA256SUMS", folder / "SHA256SUMS.sig"])
    print(f"\n{tag}: {len(files)} archives signed in {folder}")
    if not args.no_sdk:
        commit = subprocess.run(["git", "rev-parse", "HEAD"], cwd=ROOT, check=True, capture_output=True,
                                text=True).stdout.strip()
        sdk_folder = args.sdk_out or args.out / f"sdk-{commit}"
        build_sdk(commit, config, args, sdk_folder)
        print(f"\nsdk-{commit}: upload these files as their own release (tag sdk-{commit}, pre-release, not latest):")
        for path in sorted(sdk_folder.iterdir()):
            print(f"  {path.name} ({path.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
