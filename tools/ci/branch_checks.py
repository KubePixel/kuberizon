#!/usr/bin/env python3
"""The checks an engine branch needs before it is merged, that the tests of the touched crates do not make.

    python3 tools/ci/branch_checks.py            # all, cheapest first; stops at the first failure
    python3 tools/ci/branch_checks.py wasm-guest # only the named ones

  mixin-keys    no answer is twice in docs/mod-api/mixin-targets.tsv (a merge can keep both sides' row)
  ignored-rows  every ignored test has its row (check_ignored_test_rows.py)
  mod-api       the generated mod API files are the ones `cargo run -p xtask -- mod-api` writes
  mod-package   `cargo test -p horizon-mod-package` (the wire goldens)
  examples      `cargo check -p horizon-client-lib --examples --bins`
  wasm-guest    the wasm test guest and its shared std build against this tree's mod API

Paths come from the environment: cargo builds in CARGO_TARGET_DIR (`target/` without it), and the guest in
`wasm-guest` inside that. It leaves the working tree as it was, except that a stale mod API is written out for
you to commit.
"""
import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MIXINS = ROOT / "docs/mod-api/mixin-targets.tsv"
FIXTURE = ROOT / "crates/horizon-mod-wasm/tests/fixture"
TARGET = ROOT / os.environ.get("CARGO_TARGET_DIR", "target")


class Failed(Exception):
    """A check failed; the message says what to do."""


def run(*command, cwd=ROOT, stdout=None, **env):
    if subprocess.run(command, cwd=cwd, stdout=stdout, env={**os.environ, **env}).returncode:
        raise Failed(f"`{' '.join(map(str, command))}` failed; its output is above")


def duplicate_keys(text):
    """The answers (class, member, status, route, selector) with more than one row, and their line numbers."""
    lines = {}
    for number, line in enumerate(text.splitlines(), 1):
        if number > 1 and line and not line.startswith("#"):
            columns = line.split("\t")
            lines.setdefault((*columns[1:3], *columns[5:8]), []).append(number)
    return {key: at for key, at in lines.items() if len(at) > 1}


def mixin_keys():
    if found := duplicate_keys(MIXINS.read_text(encoding="utf-8")):
        rows = "\n".join(f"  {'#'.join(key[:2])}: lines {', '.join(map(str, at))}" for key, at in found.items())
        raise Failed(f"{MIXINS.relative_to(ROOT)} has an answer in two rows; keep one:\n{rows}")


def ignored_rows():
    run(sys.executable, "tools/ci/check_ignored_test_rows.py")


def working_tree():
    commands = (["git", "diff", "HEAD"], ["git", "ls-files", "--others", "--exclude-standard"])
    return [subprocess.run(c, cwd=ROOT, check=True, capture_output=True).stdout for c in commands]


def mod_api():
    before = working_tree()
    run("cargo", "run", "-q", "-p", "xtask", "--", "mod-api", stdout=subprocess.DEVNULL)  # build script lines
    if working_tree() != before:
        raise Failed("the generated mod API files were stale and are now up to date; commit them (git status)")


def mod_package():
    run("cargo", "test", "-q", "-p", "horizon-mod-package")


def examples():
    run("cargo", "check", "-q", "-p", "horizon-client-lib", "--examples", "--bins")


def wasm_guest():
    run("cargo", "build", "-q", "-p", "cargo-horizon-mod")
    tool = TARGET / "debug" / ("cargo-horizon-mod.exe" if os.name == "nt" else "cargo-horizon-mod")
    out = TARGET / "wasm-guest"
    out.mkdir(parents=True, exist_ok=True)
    std = out / "horizon-wasm-std.wasm"
    manifest = FIXTURE / "horizon-mod.toml"
    committed = manifest.read_bytes()
    try:
        run(tool, "horizon-mod", "build", "--wasm", cwd=FIXTURE, CARGO_TARGET_DIR=str(out))
        run(tool, "horizon-mod", "wasm-std", std, cwd=FIXTURE, CARGO_TARGET_DIR=str(out))
    finally:
        # The build writes this guest's own hash and toolchain into it.
        manifest.write_bytes(committed)
    print(f"  HORIZON_WASM_FIXTURE={FIXTURE / 'target/horizon-mod/wasm_fixture.hmod'}\n  HORIZON_WASM_STD={std}")


CHECKS = {f.__name__.replace("_", "-"): f
          for f in (mixin_keys, ignored_rows, mod_api, mod_package, examples, wasm_guest)}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("checks", nargs="*", metavar="CHECK", help=f"any of {', '.join(CHECKS)}")
    names = parser.parse_args().checks or list(CHECKS)
    if unknown := [name for name in names if name not in CHECKS]:
        parser.error(f"no check {', '.join(unknown)}; there are {', '.join(CHECKS)}")
    row = "{}\tnet/A\t{}\t1\tinject\thook\ttick\tHEAD\n"
    assert list(duplicate_keys("head\n" + row.format(1, "a") + row.format(2, "b") + row.format(3, "a")).values()) == [[2, 4]]
    for name in names:
        print(f"== {name}", flush=True)
        try:
            CHECKS[name]()
        except Failed as problem:
            print(f"branch_checks: {name} FAILED: {problem}", file=sys.stderr)
            return 1
    print(f"branch_checks: ok ({', '.join(names)})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
