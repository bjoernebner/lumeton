#!/usr/bin/env bash
# Runs a command in the build container, a distrobox with everything Lumeton needs to build. Creates
# the container on first use and again when tools/build-box/Containerfile changes. The command runs in `src`.
#
#   cd src
#   ./box.sh ./build.sh --linux
#   ./box.sh cargo test --workspace
#   ./box.sh                        open a shell
#
# The container builds into src/target/box, separate from native builds. Start the app natively with
# ./run.sh.
set -euo pipefail
cd "$(dirname "$0")"

box=lumeton-build
containerfile=../tools/build-box/Containerfile

if ! command -v distrobox >/dev/null; then
  echo "box.sh needs distrobox (https://distrobox.it). Or build natively, see .github/CONTRIBUTING.md." >&2
  exit 1
fi
if command -v podman >/dev/null; then
  manager=podman
elif command -v docker >/dev/null; then
  manager=docker
else
  echo "box.sh needs podman or docker to build the box image." >&2
  exit 1
fi

image="localhost/$box:$(sha256sum "$containerfile" | cut -c1-12)"
current_image="$("$manager" inspect "$box" --format '{{.ImageName}}' 2>/dev/null || true)"
if [[ "$current_image" != "$image" ]]; then
  echo "Creating the build box $box (first use or changed $containerfile), this takes a few minutes."
  "$manager" build --tag "$image" --file "$containerfile" ../tools/build-box
  if [[ -n "$current_image" ]]; then
    distrobox rm --force "$box"
  fi
  distrobox create --yes --name "$box" --image "$image"
fi

# rustup keeps its toolchains in the home directory, which the container shares. rust-toolchain.toml
# names the version.
setup='export PATH="$HOME/.cargo/bin:$PATH"
if [[ ! -x "$HOME/.cargo/bin/rustup" ]]; then
  rustup-init -y --no-modify-path --default-toolchain none >/dev/null
fi
export CARGO_TARGET_DIR="$PWD/target/box"'

if [[ $# -eq 0 ]]; then
  exec distrobox enter "$box" -- bash -c "cd \"$PWD\" && $setup && exec bash"
fi
exec distrobox enter "$box" -- bash -c "cd \"$PWD\" && $setup && exec \"\$@\"" bash "$@"
