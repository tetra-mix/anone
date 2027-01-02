#!/bin/bash
# Builds the installer for Windows on an x86_64 Linux, and puts it into target/windows. It needs mingw-w64, nsis, cmake and libclang,
# `rustup target add x86_64-pc-windows-gnu`, and `pnpm ambit` before.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
cd "$root"
# A folder of its own. Both compilers for C look there, and not among what is built for this system.
export CARGO_TARGET_DIR="$root/target/for-windows" CARGO_INCREMENTAL=0
export ANONE_SERVER_URL="${ANONE_SERVER_URL:-https://anone.ryouma1128.workers.dev}"
export CC_x86_64_pc_windows_gnu="$here/cc" CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$here/link-gcc"
pnpm --filter @anone/desktop tauri build --target x86_64-pc-windows-gnu --bundles nsis --features ambit,llama \
  --config src-tauri/tauri.ambit.conf.json
mkdir -p target/windows
cp "$CARGO_TARGET_DIR"/x86_64-pc-windows-gnu/release/bundle/nsis/anone_*_x64-setup.exe target/windows/anone-windows-setup.exe
