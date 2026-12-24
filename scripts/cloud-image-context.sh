#!/usr/bin/env bash
# The build context of the copy-only cloud image (curvyo-sync-server/Dockerfile; specs/yccg-cloud
# criterion 96, adrs.md §e.1) in target/cloud-image/: the static server binary per architecture,
# the web app, the licences and the empty volume mount point. The Dockerfile only copies these.
#
#   (cd frontend && npm run build:wasm && npm run build)
#   scripts/cloud-image-context.sh amd64 arm64
#   docker buildx build -f curvyo-sync-server/Dockerfile --platform linux/amd64,linux/arm64 target/cloud-image
#
# The binaries are built with `cargo zigbuild` (a CI tool, MIT OR Apache-2.0, not a crate of the
# product); CLOUD_IMAGE_CARGO="cargo build" builds the host's musl target with musl-tools instead
# (the amd64 smoke build of proxy-examples.yml). `cargo deny check` must pass before the licence
# list is taken from `cargo deny list`.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
out="$root/target/cloud-image"
build=${CLOUD_IMAGE_CARGO:-cargo zigbuild}
arches=("$@")
if [ ${#arches[@]} -eq 0 ]; then
  arches=(amd64)
fi

if [ ! -f "$root/frontend/dist/index.html" ] || [ ! -f "$root/frontend/dist/version.txt" ]; then
  echo "frontend/dist is missing: build the web app first (cd frontend && npm run build)" >&2
  exit 1
fi

rm -rf "$out"
mkdir -p "$out/data" "$out/licenses"
cp -R "$root/frontend/dist" "$out/web"

for arch in "${arches[@]}"; do
  case "$arch" in
    amd64) triple=x86_64-unknown-linux-musl ;;
    arm64) triple=aarch64-unknown-linux-musl ;;
    *) echo "unknown architecture $arch (amd64 or arm64)" >&2; exit 2 ;;
  esac
  rustup target add "$triple"
  (cd "$root" && $build --release --locked -p curvyo-sync-server --target "$triple")
  mkdir -p "$out/$arch"
  cp "$root/target/$triple/release/curvyo-sync-server" "$out/$arch/curvyo-sync-server"
done

cp "$root/LICENSE" "$out/licenses/LICENSE"
(cd "$root" && cargo deny check)
(cd "$root" && cargo deny --manifest-path curvyo-sync-server/Cargo.toml list -f tsv) \
  > "$out/licenses/THIRD-PARTY.tsv"
echo "cloud image context in $out (${arches[*]})"
