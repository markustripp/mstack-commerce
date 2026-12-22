#!/usr/bin/env bash
# Authenticate for these pulls only. No package token in test or scanning containers.
set -euo pipefail
cd "$(dirname "$0")/.."
config=$(mktemp -d)
trap 'rm -rf "$config"' EXIT
printf '%s' "$GHCR_TOKEN" | docker --config "$config" login ghcr.io -u "$GITHUB_ACTOR" --password-stdin
unset GHCR_TOKEN
for app in auth hub cms; do
  image=$(scripts/image.sh "$app" --pinned)
  docker --config "$config" pull --platform linux/arm64 "$image"
done
