#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mode="${1:-check}"
case "$mode" in
  generate|check) ;;
  *) echo "usage: $0 generate|check" >&2; exit 2 ;;
esac
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
for workflow in ci pipeline; do
  {
    printf '# Generated from ci/workflows.cue; run mise run ci:gen.\n'
    (cd ci; cue export -e "workflows.$workflow" --out yaml)
  } > "$tmp/$workflow.yml"
  if [[ "$mode" == generate ]]; then
    cp "$tmp/$workflow.yml" ".github/workflows/$workflow.yml"
  else
    diff -u ".github/workflows/$workflow.yml" "$tmp/$workflow.yml"
  fi
done
