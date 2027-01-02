#!/bin/bash
# Builds the app for Linux as a deb and an AppImage, and puts both into target/linux. It needs Docker, and `pnpm ambit` before.
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
docker build --platform linux/amd64 -t anone-linux "$root/scripts/linux"
# What it builds and installs stays apart from that of this system. The bundler itself is an AppImage, which cannot be mounted here.
docker run --rm --platform linux/amd64 -v "$root:/anone" -v anone-linux:/cache -w /anone \
  -e CARGO_TARGET_DIR=/cache/target -e XDG_CACHE_HOME=/cache/home -e APPIMAGE_EXTRACT_AND_RUN=1 -e CI=true \
  -e ANONE_SERVER_URL="${ANONE_SERVER_URL:-https://anone.ryouma1128.workers.dev}" -e OWNER="$(id -u):$(id -g)" anone-linux bash -euc '
    pnpm install --frozen-lockfile --store-dir /cache/pnpm
    rm -rf /cache/target/release/bundle
    pnpm --filter @anone/desktop tauri build --features ambit,llama --config src-tauri/tauri.ambit.conf.json --bundles deb,appimage
    mkdir -p target/linux
    cp /cache/target/release/bundle/deb/*.deb target/linux/anone-linux.deb
    cp /cache/target/release/bundle/appimage/*.AppImage target/linux/anone-linux.AppImage
    chown -R "$OWNER" target node_modules apps/*/node_modules apps/desktop/dist packages/*/node_modules vendor/models'
