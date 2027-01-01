#!/usr/bin/env bash
# Makes the fixture types of the factory library (assets/library/fixtureTypes and its gobo pictures in
# assets/library/gobos) from the Open Fixture Library (OFL) and the fixture files of QLC+, and lists
# what is new, changed and gone. It does not commit. Shows have their own copies of their types, so
# they do not change.
#
#   tools/fixture-types.sh                   from the states in tools/fixture-types.json
#   tools/fixture-types.sh --newest          from the newest state of both
#   tools/fixture-types.sh --ofl <commit>    from this commit of the OFL, by its full hash
#   tools/fixture-types.sh --qlcplus <commit>
#   tools/fixture-types.sh --assemble        only puts together and checks what ships, without sources
#
# Both sources go into src/target/fixture-types, and no code of theirs is run. Until everything is
# checked, nothing in the library changes. A gobo picture that no type uses any more stays, because
# the copies in shows and stages name it.
#
# In tools/fixture-types:
#   generated/           a type of every mode; a run makes them again, so nobody edits them
#   cleaned/             types someone corrected, under the same path; a run never changes them, and
#                        they ship instead of the made ones
#   verdicts.json        what was decided for the types of a lamp: "cleaned", "good" (ships as made)
#                        or {"unusable": "<reason>"}; a run fills in the source file and its SHA-256
#                        and tells when that file has changed or is gone
#   lamps.jsonl          the source of each lamp, and its types that do not ship as they are
#   open.jsonl           what the made types leave open, one channel a line, by lamp
#   open-programs.jsonl  the same for programs, speeds and maintenance
set -euo pipefail
cd "$(dirname "$0")/.."

library=assets/library
types=tools/fixture-types
states=tools/fixture-types.json
work="$PWD/src/target/fixture-types"

declare -A url=(
  [ofl]=https://github.com/OpenLightingProject/open-fixture-library.git
  [qlcplus]=https://github.com/mcallegari/qlcplus.git
)
declare -A folders=(
  [ofl]='/LICENSE /fixtures/ /resources/gobos/'
  [qlcplus]='/COPYING /resources/fixtures/ /resources/gobos/'
)
declare -A commit
for source in ofl qlcplus; do
  commit[$source]="$(node -p "require('./$states').$source")"
done

usage() {
  sed -n '2,/^set /{/^#/!d;s/^# \{0,1\}//;p}' "$0"
}
only_assemble=
while [[ $# -gt 0 ]]; do
  case "$1" in
    --assemble) only_assemble=yes ;;
    --newest) commit[ofl]=HEAD commit[qlcplus]=HEAD ;;
    --ofl | --qlcplus)
      commit[${1#--}]="${2:?$1 needs a commit}"
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      exit 1
      ;;
  esac
  shift
done

# get <source>: only the folders above, so the rest of its history and code never arrives.
get() {
  local folder="$work/$1"
  local -a git=(git -C "$folder" -c core.autocrlf=false -c core.hooksPath=/dev/null)
  if [[ ! -d "$folder/.git" ]]; then
    git init --quiet "$folder"
    "${git[@]}" remote add origin "${url[$1]}"
    # The words are separate patterns.
    # shellcheck disable=SC2086
    "${git[@]}" sparse-checkout set --no-cone ${folders[$1]}
  fi
  "${git[@]}" fetch --quiet --depth 1 --filter=blob:none origin "${commit[$1]}"
  "${git[@]}" checkout --quiet --force --detach FETCH_HEAD
  "${git[@]}" clean --quiet --force -d -x
  commit[$1]="$("${git[@]}" rev-parse HEAD)"
  echo "$1 ${commit[$1]:0:7} ($("${git[@]}" show --no-patch --format=%cs HEAD))"
}

in_box=()
if command -v distrobox >/dev/null; then
  in_box=(./box.sh)
fi

# run <test>: runs one of the two tools in src/engine/src/factory_types.
run() {
  if ! (cd src && "${in_box[@]}" env LUMETON_FIXTURE_TYPES="$work" cargo test -p lumeton-engine --lib \
    "$1" -- --ignored) >"$work/check.log" 2>&1; then
    cat "$work/check.log" >&2
    echo "The factory types cannot be made. $library is unchanged." >&2
    exit 1
  fi
}

# replace <folder> <parent>: moves the new folder to its place and keeps the old one in $work/old.
replace() {
  # Without the test this would empty the folder.
  [[ -d "$work/new/$1" ]]
  if [[ -d "$2/$1" ]]; then
    mv "$2/$1" "$work/old/"
  fi
  mv "$work/new/$1" "$2/"
}

make_types() {
  get ofl
  get qlcplus
  echo "Lumeton makes a type of every mode and checks them, this takes a minute or two."
  run make_the_factory_types
  [[ -d "$work/new/gobos" ]]
  replace generated "$types"
  mv "$work/new/"*.jsonl "$types/"
  mkdir -p "$library/gobos"
  cp "$work/new/gobos/"* "$library/gobos/"
  cp "$work/ofl/LICENSE" assets/licenses/ofl/LICENSE
  cp "$work/qlcplus/COPYING" assets/licenses/qlcplus/LICENSE
  printf '{\n  "ofl": "%s",\n  "qlcplus": "%s"\n}\n' "${commit[ofl]}" "${commit[qlcplus]}" >"$states"
  cat "$work/made.txt"
}

mkdir -p "$work" "$types"
rm -rf "$work/new" "$work/old"
mkdir -p "$work/new" "$work/old"
[[ -f "$types/verdicts.json" ]] || echo '{}' >"$types/verdicts.json"
if [[ -z "$only_assemble" ]]; then
  make_types
fi
run assemble_the_factory_types
replace fixtureTypes "$library"
mv "$work/new/verdicts.json" "$types/"

cat "$work/changes.txt"
echo
echo "Gobo pictures a source names but does not have: $work/pictures.txt"
echo "Next: cargo test --workspace in src, git add $library assets/licenses $types $states, commit."
