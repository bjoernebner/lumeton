#!/usr/bin/env bash
# Builds the engine host and the UI and packs them, all in src/build/desktop. The release workflow uses
# this script too.
set -euo pipefail
cd "$(dirname "$0")"

usage() {
  cat <<'EOF'
Usage: ./build.sh [target ...]

  --linux      Linux AppImage, and the unpacked app that ./run.sh starts
  --flatpak    Linux Flatpak; needs flatpak-builder and the remote flathub
  --windows    Windows ZIP; on Windows also the installer
  --mac        two .dmg files, for Apple chips and for Intel; only on a Mac
  (none)       --linux --windows

Build natively (needs the packages in .github/CONTRIBUTING.md) or in the
container: ./box.sh ./build.sh [target ...]. The container has everything for
--linux and --windows, including mingw-w64.
EOF
}

linux_packages=()
windows_packages=()
for_mac=0
if [[ $# -eq 0 ]]; then
  set -- --linux --windows
fi
for arg in "$@"; do
  case "$arg" in
    --linux) linux_packages+=(AppImage) ;;
    --flatpak) linux_packages+=(flatpak) ;;
    --windows) windows_packages=(zip) ;;
    --mac) for_mac=1 ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown target: $arg" >&2
      usage >&2
      exit 1
      ;;
  esac
done

case "$(uname -s)" in
  MINGW* | MSYS*) on_windows=1 ;;
  *) on_windows=0 ;;
esac
if [[ $for_mac -eq 1 && "$(uname -s)" != Darwin ]]; then
  echo "--mac only works on a Mac: the tools that sign the app and make the .dmg are part of macOS." >&2
  exit 1
fi

target_dir="$(cargo metadata --format-version 1 --no-deps | node -p 'JSON.parse(fs.readFileSync(0)).target_directory')"

# ALSA for audio, D-Bus for real-time priority.
check_linux_libraries() {
  local missing=()
  if ! command -v pkg-config >/dev/null; then
    missing=(pkg-config)
  else
    for library in alsa dbus-1; do
      pkg-config --exists "$library" || missing+=("$library")
    done
  fi
  if [[ ${#missing[@]} -gt 0 ]]; then
    echo "Missing development files: ${missing[*]}." >&2
    echo "Install them (see .github/CONTRIBUTING.md) or build in the container: ./box.sh ./build.sh $*" >&2
    exit 1
  fi
}

build_ui() {
  echo "Building the UI"
  (
    cd ui
    [[ -d node_modules ]] || npm ci
    npm run build
  )
}

# stage_host <built file>: copies the engine host to where electron-builder.yml expects it.
stage_host() {
  rm -rf build/host-bin
  mkdir -p build/host-bin
  cp "$1" build/host-bin/
}

build_linux_host() {
  echo "Building the engine host for Linux"
  cargo build --release -p lumeton-host
  stage_host "$target_dir/release/lumeton"
}

build_windows_host() {
  echo "Building the engine host for Windows"
  if [[ $on_windows -eq 1 ]]; then
    cargo build --release -p lumeton-host
    stage_host "$target_dir/release/lumeton.exe"
    return
  fi
  if ! command -v x86_64-w64-mingw32-g++ >/dev/null; then
    echo "Building for Windows on Linux needs mingw-w64 with C++ (x86_64-w64-mingw32-g++)." >&2
    echo "Install it, or build in the container: ./box.sh ./build.sh --windows" >&2
    exit 1
  fi
  local triple=x86_64-pc-windows-gnu
  make_link_build_with_mingw
  cargo build --release -p lumeton-host --target "$triple"
  stage_host "$target_dir/$triple/release/lumeton.exe"
}

# The C++ library of Ableton Link is written for Microsoft's compiler: it spells the Windows headers in a way that
# only a file system without case finds, and uses the word `interface`, which they define. mingw also needs its C++
# library named after everything else, and linked in, because no Windows has its DLL.
make_link_build_with_mingw() {
  local headers="$target_dir/link-mingw"
  mkdir -p "$headers"
  touch "$headers"/{Windows,WinSock2,WS2tcpip}.h
  cat >"$headers/first.h" <<'HEADER'
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <iphlpapi.h>
#include <avrt.h>
#undef interface
HEADER
  export CXXFLAGS_x86_64_pc_windows_gnu="-I$headers -include first.h -DNOMINMAX"
  local libraries="-Bstatic,-lstdc++,-lwinpthread,-Bdynamic,-lgcc_eh,-lgcc,-lmingwex,-lmingw32,-lmsvcrt,-lkernel32"
  export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C link-arg=-Wl,--start-group,$libraries,--end-group"
}

# build_mac <chip in the file name> <Rust target> <switch of electron-builder>
build_mac() {
  echo "Building the engine host for Macs, $2"
  rustup target add "$2"
  cargo build --release -p lumeton-host --target "$2"
  stage_host "$target_dir/$2/release/lumeton"
  pack "$3" --mac dmg "-c.dmg.artifactName=Lumeton-mac-$1.dmg"
}

# pack <switch for the chip> <switch for the system> <package ...>
pack() {
  echo "Packing: ${*:3}"
  (
    cd ui
    # Some editors set this in their terminal, and Electron would then start as plain Node.
    unset ELECTRON_RUN_AS_NODE
    # Otherwise electron-builder publishes when it finds a git tag.
    npx electron-builder --config electron-builder.yml --publish never "$@"
  )
}

if [[ ${#linux_packages[@]} -gt 0 ]]; then
  check_linux_libraries "$@"
fi
build_ui
rm -f build/desktop/Lumeton-*
if [[ ${#linux_packages[@]} -gt 0 ]]; then
  build_linux_host
  pack --x64 --linux "${linux_packages[@]}"
fi
if [[ ${#windows_packages[@]} -gt 0 ]]; then
  build_windows_host
  # electron-builder has to run the uninstaller once to make the installer, which only works on
  # Windows.
  [[ $on_windows -eq 0 ]] || windows_packages+=(nsis)
  pack --x64 --win "${windows_packages[@]}"
fi
if [[ $for_mac -eq 1 ]]; then
  # Downloads Electron with the licenses of Chromium for the .dmg, which npm does not. Without them
  # electron-builder only warns.
  (cd ui && npx --no install-electron)
  build_mac apple aarch64-apple-darwin --arm64
  build_mac intel x86_64-apple-darwin --x64
fi

echo "Built:"
ls -lh build/desktop/Lumeton-*
