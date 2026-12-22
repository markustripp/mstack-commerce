#!/usr/bin/env bash
# No Docker socket or deployment credentials in scanning containers.
set -euo pipefail
cd "$(dirname "$0")/.."
cache=${TRIVY_CACHE_DIR:-${XDG_CACHE_HOME:-$HOME/.cache}/commerce-trivy}
mkdir -p "$cache"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
trivy() {
  docker run --rm -v "$cache:/root/.cache/trivy" -v "$scratch:/scan:ro" \
    aquasec/trivy@sha256:6c905f47039ccead7e05e9c452b9a880e02d5a410d7eb6b70fa71fd9f7f54a36 \
    "$1" --no-progress --scanners vuln --severity HIGH,CRITICAL --exit-code 1 "${@:2}"
}
if [[ ${1:-} == image ]]; then
  docker save "$2" -o "$scratch/image.tar"
  trivy image --ignore-unfixed --input /scan/image.tar
  exit
fi
status=0
docker run --network none --rm -v "$PWD:/src:ro" -w /src \
  ghcr.io/gitleaks/gitleaks@sha256:c00b6bd0aeb3071cbcb79009cb16a60dd9e0a7c60e2be9ab65d25e6bc8abbb7f \
  git . --redact --no-banner || status=1
for lock in apps/*/Cargo.lock apps/*/{,web/}{package-lock.json,pnpm-lock.yaml}; do
  [[ -f $lock ]] || continue
  mkdir -p "$scratch/${lock%/*}"
  cp "$lock" "$scratch/$lock"
done
trivy fs --include-dev-deps /scan || status=1
if [[ ${1:-} == daily ]]; then
  curl -fsS https://raw.githubusercontent.com/markustripp/mstack/main/mstack.json > "$scratch/registry.json"
  node --input-type=module - "$scratch/registry.json" apps/*/mstack.json <<'JS' || status=1
import { readFileSync } from 'node:fs';
const modules = path => JSON.parse(readFileSync(path)).modules;
const registry = modules(process.argv[2]);
for (const path of process.argv.slice(3)) {
  for (const [name, local] of Object.entries(modules(path))) {
    const latest = registry[name]?.version;
    if (!latest || local.localeCompare(latest, 'en', {numeric: true}) < 0) {
      console.error(path, name, local, 'upstream', latest ?? 'missing');
      process.exitCode = 1;
    }
  }
}
JS
  for app in auth hub cms; do
    image=$(scripts/image.sh "$app" --pinned)
    docker save "$image" -o "$scratch/image.tar"
    trivy image --input /scan/image.tar || status=1
  done
  trivy image --platform linux/arm64 "$(scripts/image.sh postgres)" || status=1
  for file in apps/*/Dockerfile; do
    docker build --pull --platform linux/arm64 -t commerce-audit:local "${file%/*}"
    docker save commerce-audit:local -o "$scratch/image.tar"
    trivy image --input /scan/image.tar || status=1
  done
fi
exit "$status"
