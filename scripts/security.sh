#!/usr/bin/env bash
# No Docker socket or deployment credentials in scanning containers.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} == image ]]; then
  exec bash .github/scan.sh "${2:?image required}" --ignore-unfixed
fi
status=0
docker run --network none --rm -v "$PWD:/src:ro" -w /src \
  ghcr.io/gitleaks/gitleaks@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f \
  git . --redact --no-banner || status=1
bash .github/scan.sh || status=1
if [[ ${1:-} == daily ]]; then
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  apps=()
  for file in apps/*/Cargo.toml; do apps+=("${file%/*}"); done
  git clone --depth 1 --branch main https://github.com/markustripp/mstack.git "$scratch/registry" &&
    git -C "$scratch/registry" rev-parse HEAD &&
    python3 .github/check-kit.py "$scratch/registry" "${apps[@]}" || status=1
  for app in auth hub cms; do
    image=$(scripts/image.sh "$app" --pinned) &&
      bash .github/scan.sh "$image" || status=1
  done
  postgres=$(scripts/image.sh postgres) &&
    docker pull --platform linux/arm64 "$postgres" &&
    bash .github/scan.sh "$postgres" || status=1
  for app in "${apps[@]}"; do
    image="commerce-audit:${app##*/}"
    docker build --pull --platform linux/arm64 -t "$image" "$app" &&
      bash .github/scan.sh "$image" || status=1
  done
fi
exit "$status"
