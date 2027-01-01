#!/usr/bin/env bash
# Starts the unpacked desktop build, not the AppImage.
set -euo pipefail
cd "$(dirname "$0")"
app="build/desktop/linux-unpacked/lumeton"
if [[ ! -x "$app" ]]; then
  echo "Nothing to start. Run ./build.sh first." >&2
  exit 1
fi
exec "$app"
