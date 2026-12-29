#!/usr/bin/env bash
# Generates .github/workflows/{ci,ci-command}.yml from the CUE package in ci/.
#   generate vet the CUE and rewrite the YAML
#   check    (default) vet, regenerate and fail when the committed YAML differs
# Run through mise (`mise run ci:gen` / `mise run ci:check`) so the pinned cue is used.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
mode="${1:-check}"
case "$mode" in
  generate|check) ;;
  *) echo "usage: $0 generate|check" >&2; exit 2 ;;
esac

# Interim: the shared module github.com/pyrlyn/ci@v0 is not in a CUE registry yet, so
# ci/cue.mod/local-module.cue replaces it with a checkout of pyrlyn/ci at the commit the
# workflows pin. Once v0.1.0 is published, delete local-module.cue and the fetch.
shared_repo="https://github.com/pyrlyn/ci.git"
shared_sha="$(sed -n 's/^_ciSha: "\([0-9a-f]\{40\}\)"$/\1/p' "$root/ci/workflows.cue")"
[[ -n "$shared_sha" ]] || { echo "no _ciSha in ci/workflows.cue" >&2; exit 1; }
shared_dir="$root/ci/.deps/pyrlyn-ci"
if [[ "$(git -C "$shared_dir" rev-parse HEAD 2>/dev/null || true)" != "$shared_sha" ]]; then
  rm -rf "$shared_dir"
  git init -q "$shared_dir"
  git -C "$shared_dir" fetch -q --depth 1 "$shared_repo" "$shared_sha"
  git -C "$shared_dir" -c advice.detachedHead=false checkout -q FETCH_HEAD
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cd "$root/ci"
cue vet -c .
# The `# <tag>` comments come from the shared pins plus the pins this repository adds (_pins).
(cd "$shared_dir" && cue export ./steps -e '#Actions' --out json) > "$tmp/shared.json"
cue export . -e '_pins' --out json > "$tmp/own.json"
python3 -c 'import json, sys; print(json.dumps({k: v for p in sys.argv[1:] for k, v in json.load(open(p)).items()}))' \
  "$tmp/shared.json" "$tmp/own.json" > "$tmp/pins.json"

for workflow in ci ci-command; do
  {
    echo "# Generated from ci/workflows.cue; run mise run ci:gen."
    cue export . -e "workflows[\"$workflow\"]" --out yaml
  } > "$tmp/$workflow.yml"
  python3 "$shared_dir/scripts/annotate-action-pins.py" "$tmp/pins.json" "$tmp/$workflow.yml"
  if [[ "$mode" == generate ]]; then
    cp "$tmp/$workflow.yml" "$root/.github/workflows/$workflow.yml"
  else
    diff -u "$root/.github/workflows/$workflow.yml" "$tmp/$workflow.yml"
  fi
done
