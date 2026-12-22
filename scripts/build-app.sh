#!/usr/bin/env bash
# Builds the desktop app installers with the connector program inside (crx6 criterion 19, ADR 0107
# decision 1). Used by hand and by .github/workflows/release.yml.
#
#   scripts/build-app.sh [--target <triple>] [-- <extra `cargo tauri build` arguments>]
#
# Steps: `npm ci` when frontend/node_modules is missing, `cargo build --release -p curvyo-connector-server`,
# copy it to curvyo-app/binaries/curvyo-connector-server-<triple>[.exe] (git-ignored), then
# `cargo tauri build --config tauri.release.conf.json`, which puts it next to the app's executable.
# Needs the tauri CLI (`cargo install tauri-cli --locked`) and the prerequisites of the README.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
target=""
while [ $# -gt 0 ]; do
  case "$1" in
    --target) target="${2:?--target needs a triple}"; shift 2 ;;
    --) shift; break ;;
    *) echo "build-app.sh: unknown argument $1" >&2; exit 2 ;;
  esac
done
triple="${target:-$(rustc -vV | sed -n 's/^host: //p')}"
exe=""
case "$triple" in *windows*) exe=".exe" ;; esac
target_args=()
[ -n "$target" ] && target_args=(--target "$target")

# The frontend itself (wasm, tsc, vite) is built by `beforeBuildCommand` of tauri.conf.json.
[ -d "$root/frontend/node_modules" ] || (cd "$root/frontend" && npm ci)

cd "$root"
cargo build --release -p curvyo-connector-server ${target_args[@]+"${target_args[@]}"}
if [ -n "$target" ]; then built="target/$target/release"; else built="target/release"; fi
mkdir -p curvyo-app/binaries
cp "$built/curvyo-connector-server$exe" "curvyo-app/binaries/curvyo-connector-server-$triple$exe"

cd curvyo-app
cargo tauri build --config tauri.release.conf.json ${target_args[@]+"${target_args[@]}"} "$@"
