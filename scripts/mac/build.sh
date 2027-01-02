#!/bin/bash
# Builds the app for the Mac, and puts it into target/mac: as anone.app for updates, and as a disk image to download. It needs
# `pnpm ambit` before. The disk image is not made by Tauri, which needs a Finder that someone has signed in to.
set -euo pipefail
cd "$(dirname "$0")/../.."
export ANONE_SERVER_URL="${ANONE_SERVER_URL:-https://anone.ryouma1128.workers.dev}"
pnpm --filter @anone/desktop tauri build --bundles app --features ambit,llama --config src-tauri/tauri.ambit.conf.json
rm -rf target/mac && mkdir -p target/mac
cp -R target/release/bundle/macos/anone.app target/mac/
# With a broken seal macOS says that the app is damaged.
codesign --verify --deep --strict target/mac/anone.app
python3 -m venv target/dmgbuild
target/dmgbuild/bin/pip install --quiet dmgbuild==2.0.0
target/dmgbuild/bin/dmgbuild -s scripts/mac/dmg.py anone target/mac/anone-mac.dmg
