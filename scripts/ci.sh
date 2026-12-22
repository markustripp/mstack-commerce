#!/usr/bin/env bash
# Run on an ARM64 builder. Reuse unchanged peers for the isolated integration test.
set -euo pipefail
cd "$(dirname "$0")/.."
base=${1:-}
tag=$(git rev-parse HEAD)
if [[ -n $(git status --porcelain) ]]; then
  [[ -z ${RELEASE_DIR:-} ]] || { echo "Release requires a clean checkout" >&2; exit 1; }
  tag=local-check
fi
changed=$(./scripts/changed.sh "$base")
sed -E 's/\$\{[A-Z_]+:\?\}/fixture/g' compose.yaml | docker compose -f - config -q
[[ -n "$changed" ]] || exit 0
backend=false
for app in $changed; do
  scripts/check.sh "$app"
  if [[ -f apps/$app/Cargo.toml ]]; then
    backend=true
    docker build --platform linux/arm64 --label "org.opencontainers.image.revision=$tag" \
      -t "commerce-$app:$tag" "apps/$app"
    scripts/security.sh image "commerce-$app:$tag"
    if [[ -n ${RELEASE_DIR:-} ]]; then
      mkdir -p "$RELEASE_DIR"
      docker save "commerce-$app:$tag" -o "$RELEASE_DIR/$app.tar"
      docker image inspect "commerce-$app:$tag" --format '{{.Id}}' > "$RELEASE_DIR/$app.id"
    fi
  fi
done
if $backend; then
  for app in pim inventory order; do
    image="commerce-$app:$tag"
    key=$(git rev-parse "HEAD:apps/$app")
    file="${RUNNER_TEMP:-/tmp}/commerce-peers/$app-$key.tar"
    if ! grep -Fxq "$app" <<<"$changed"; then
      if [[ -n ${RUNNER_TEMP:-} && -f $file ]]; then
        docker load -i "$file"
        docker tag "commerce-$app:$key" "$image"
      else
        docker build --platform linux/arm64 -t "$image" "apps/$app"
      fi
    fi
    if [[ -n ${RUNNER_TEMP:-} && ! -f $file ]]; then
      mkdir -p "$(dirname "$file")"
      rm -f "${file%/*}/$app-"*.tar
      docker tag "$image" "commerce-$app:$key"
      docker save "commerce-$app:$key" -o "$file"
    fi
  done
  scripts/isolated/run.sh --images "$tag"
fi
