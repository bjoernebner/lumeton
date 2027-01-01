#!/usr/bin/env bash
# What the next release is called and what is new in it, from the tags of the releases and the commits since the
# last one. .github/workflows/release.yml uses it, and it runs by hand too.
#
#   tools/next-release.sh version    27.1.0: year, month and a number that starts at 0 each month
#   tools/next-release.sh notes      the titles of the commits a user can notice something of
set -euo pipefail
cd "$(dirname "$0")/.."

next_version() {
  local month last
  # The computers of GitHub live in UTC, where the evening before is still the old month.
  month="$(TZ=Europe/Berlin date +%y.%-m)"
  last="$(git tag --list "v$month.*" | sed "s/^v$month\.//" | sort -n | tail -n 1)"
  echo "$month.$((${last:--1} + 1))"
}

notes() {
  local last
  if ! last="$(git describe --tags --abbrev=0 --match 'v[0-9]*' 2>/dev/null)"; then
    echo "The first release."
    return
  fi
  git log --no-merges --reverse --format='- %s' "$last..HEAD" |
    { grep -vE '^- (Docs|Tests|Code|Build|Website):' || echo "Small changes under the hood."; }
}

case "${1:-}" in
  version) next_version ;;
  notes) notes ;;
  *)
    echo "Usage: tools/next-release.sh version|notes" >&2
    exit 1
    ;;
esac
