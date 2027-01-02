#!/bin/bash
# anone 0.1.1 の配布ファイルに、更新用の鍵で署名して、GitHub に載せる6つのファイルをそろえる。公開はしない。
set -euo pipefail
commit=ffb4f721b29a8165282f4e694b786884f77201fc
here=$(cd "$(dirname "$0")" && pwd)
repo=${ANONE:-$HOME/Documents/anone/anone-next}
same() { [ "$(shasum -a 256 "$here/$1" | cut -d' ' -f1)" = "$2" ] || { echo "違うファイルです: $1"; exit 1; }; }
same anone.app.tar.gz 3fb2697b8a392aaad425ddab2cbcd5a971f2cb177a8195930fcc46ec9198d9fb
same anone-mac.dmg b8e122cc107f46dadf4e55930ba032a29961a19cc46302b257da105c248edbed
same anone-windows-setup.exe 435b4dd21c1360a60faf6a9e2907189e73d77dadb888711cc9eb544bfa1e6425
same anone-linux.AppImage cf440c6d82b3166eef0366dfa3c9f09c562a758042e7fc89b670dfa03a22d55b
same anone-linux.deb a2fb746c8ac2a3ca62806713a0a4f003bc3b147705427542f8b3ef57f71806c8

# 今いる子のまま更新できるように、どの子で動くかをファイルに書いておく。データには触らない。
if [ -z "${NO_PROFILE:-}" ]; then
  data="$HOME/Library/Application Support/dev.tetra-mix.anone"
  mkdir -p "$data"
  [ -e "$data/profile" ] || echo home > "$data/profile"
  echo "この Mac の anone は「$(cat "$data/profile")」の子で動きます。"
fi

cd "$repo"
git fetch --quiet origin "$commit"
git checkout --quiet --detach "$commit"
app=$(mktemp -d)
tar -xzf "$here/anone.app.tar.gz" -C "$app"

export TAURI_SIGNING_PRIVATE_KEY_PATH="${TAURI_SIGNING_PRIVATE_KEY_PATH:-$HOME/.tauri/anone.key}"
read -rsp '更新用の鍵のパスワード: ' TAURI_SIGNING_PRIVATE_KEY_PASSWORD; echo
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
node scripts/release.mjs "$app" "$here/anone-mac.dmg" "$here/anone-windows-setup.exe" "$here/anone-linux.AppImage" "$here/anone-linux.deb" \
  'Mac の CPU とメモリの使いすぎを直し、話しかける頻度を選べるようにしました。'
unset TAURI_SIGNING_PRIVATE_KEY_PASSWORD
rm -rf "$app"
pbcopy < "$here/notes.md"
echo '署名できました。開いたページに、コピー済みの説明文を貼り、開いたフォルダの6つのファイルを載せて公開してください。'
open target/release-files
open "https://github.com/tetra-mix/anone/releases/new?tag=v0.1.1&target=$commit&title=anone+0.1.1"
