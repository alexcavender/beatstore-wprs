#!/usr/bin/env bash
# Check GitHub for a newer cullenwebber/wprs tag and bump ARG WPRS_VERSION in Dockerfile.
# Usage:
#   ./docker/wprs/bump-wprs-version.sh           # bump if newer
#   ./docker/wprs/bump-wprs-version.sh --check   # print status only
set -euo pipefail

ROOT="$(cd "$(dirname "$0")" && pwd)"
DOCKERFILE="${WPRS_DOCKERFILE:-$ROOT/Dockerfile}"
REPO_URL="${WPRS_REPO_URL:-https://github.com/cullenwebber/wprs.git}"
CHECK_ONLY=0

for arg in "$@"; do
  case "$arg" in
    --check|-n) CHECK_ONLY=1 ;;
    -h|--help)
      echo "Usage: $0 [--check]"
      echo "  Default: bump ARG WPRS_VERSION in $DOCKERFILE when a newer tag exists."
      echo "  --check: report only; do not edit the Dockerfile."
      exit 0
      ;;
    *)
      echo "Unknown argument: $arg" >&2
      exit 2
      ;;
  esac
done

if [[ ! -f "$DOCKERFILE" ]]; then
  echo "Dockerfile not found: $DOCKERFILE" >&2
  exit 1
fi

current="$(
  sed -nE 's/^ARG[[:space:]]+WPRS_VERSION=([^[:space:]]+).*/\1/p' "$DOCKERFILE" | head -n1
)"
if [[ -z "$current" ]]; then
  echo "Could not read ARG WPRS_VERSION from $DOCKERFILE" >&2
  exit 1
fi

# Prefer git tags (no API quota). Fall back to GitHub Releases API.
latest=""
if latest_ref="$(git ls-remote --tags --refs "$REPO_URL" 'v*' 2>/dev/null)"; then
  latest="$(
    printf '%s\n' "$latest_ref" \
      | awk '{print $2}' \
      | sed 's#refs/tags/##' \
      | sed 's/^v//' \
      | sort -V \
      | tail -n1
  )"
fi

if [[ -z "$latest" ]]; then
  api="https://api.github.com/repos/cullenwebber/wprs/releases/latest"
  latest="$(
    curl -fsSL "$api" \
      | python3 -c 'import sys,json; print(json.load(sys.stdin).get("tag_name","").lstrip("v"))'
  )"
fi

if [[ -z "$latest" ]]; then
  echo "Could not determine the latest WPRS tag from $REPO_URL" >&2
  exit 1
fi

printf 'Pinned:  %s\n' "$current"
printf 'Latest:  %s\n' "$latest"

if [[ "$current" == "$latest" ]]; then
  echo "Already on the latest WPRS tag."
  exit 0
fi

# sort -V: if current sorts after latest, refuse a downgrade unless forced later.
order="$(printf '%s\n%s\n' "$current" "$latest" | sort -V | tr '\n' ' ')"
if [[ "$order" != "$current $latest " ]]; then
  echo "Pinned version is newer than the latest remote tag; leave Dockerfile unchanged."
  exit 0
fi

if [[ "$CHECK_ONLY" -eq 1 ]]; then
  echo "Update available: bump WPRS_VERSION to $latest"
  exit 0
fi

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
sed -E "s/^(ARG[[:space:]]+WPRS_VERSION=).*/\\1${latest}/" "$DOCKERFILE" >"$tmp"
mv "$tmp" "$DOCKERFILE"
trap - EXIT

echo "Updated $DOCKERFILE → WPRS_VERSION=$latest"
echo "Next: rebuild (wire-extensions.py may need edits if the new tree breaks patches)."
echo "  docker compose -f docker-compose.wprs.yml up -d --build wprs"
