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
sed -E 's/\$\{[A-Za-z0-9_]+:\?[^}]*\}/fixture/g' compose.yaml | docker compose -f - config -q
[[ -n "$changed" ]] || exit 0

pg_container=""
cleanup() {
  if [[ -n "$pg_container" ]]; then
    docker rm -f -v "$pg_container" >/dev/null 2>&1 || true
  fi
}
trap cleanup EXIT

# SQLx gives each test its own schema. No database drops or shared external credentials.
if [[ -z ${TEST_DATABASE_URL:-} ]]; then
  for app in $changed; do
    [[ -f apps/$app/Cargo.toml ]] || continue
    pg_pass=$(od -An -tx1 -N16 /dev/urandom | tr -d ' \n')
    pg_container=$(docker run -d --publish 127.0.0.1::5432 --tmpfs /var/lib/postgresql:rw \
      -e POSTGRES_PASSWORD="$pg_pass" "$(scripts/image.sh postgres)")
    for _ in {1..30}; do
      if docker exec "$pg_container" pg_isready -h 127.0.0.1 -U postgres >/dev/null 2>&1; then break; fi
      sleep 1
    done
    docker exec "$pg_container" pg_isready -h 127.0.0.1 -U postgres >/dev/null
    pg_port=$(docker port "$pg_container" 5432/tcp | awk -F: 'NR==1 { print $NF }')
    [[ $pg_port =~ ^[0-9]+$ ]] || exit 1
    export TEST_DATABASE_URL="postgresql://postgres:${pg_pass}@127.0.0.1:${pg_port}/postgres"
    break
  done
fi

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

if [[ -n "$pg_container" ]]; then
  docker rm -f -v "$pg_container" >/dev/null 2>&1 || true
  pg_container=""
fi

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
