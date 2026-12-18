#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
root=$PWD
mkdir -p target
stage=$(mktemp -d "$root/target/creative-context.XXXXXX")
trap 'rm -rf "$stage"' EXIT
cp -R Cargo.toml horizon-mod.toml src "$stage/"
if [ -d .horizon/sdk ]; then
    mkdir "$stage/.horizon"
    cp -R .horizon/sdk "$stage/.horizon/"
fi
cd "$stage"
cargo horizon-mod build
archive=target/horizon-mod/creative_context.hmod
python3 - "$archive" <<'PY'
import json, sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as archive:
    if "uses.json" not in archive.namelist():
        sys.exit("Missing uses.json. Refusing to release a build-locked package.")
    table = json.loads(archive.read("uses.json"))
    if not table.get("entries") or table.get("made_for") != next(
        line.split('"')[1] for line in archive.read("horizon-mod.toml").decode().splitlines()
        if line.startswith("horizon =")
    ):
        sys.exit("Empty or mismatched Horizon API table.")
    print("API entries:", len(table["entries"]))
PY
cargo horizon-mod fits "$archive" --build nightly
mkdir -p "$root/target/horizon-mod"
cp "$archive" "$root/$archive"
