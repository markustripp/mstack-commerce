#!/usr/bin/env bash
# Manual operator step. The CI runner has no access to the cluster.
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "$*" >&2; exit 1; }
app=${1:-}
mode=${2:-deploy}
case "$app" in pim|inventory|order) ;; *) fail "Usage: scripts/deploy.sh pim|inventory|order [--rollback]";; esac
[[ $# -le 2 && ($mode == deploy || $mode == --rollback) ]] || fail "Invalid arguments"
# Do not pass the user token to GitHub, Docker or Uncloud subprocesses.
token=${MSTACK_ADMIN_TOKEN:-}
unset MSTACK_ADMIN_TOKEN
repo=markustripp/mstack-commerce
service=commerce-$app
cluster() { uc -c commerce "$@"; }
running() { cluster ps | awk -v s="$service" '$1 == s { print $3 }'; }
[[ -z $(git status --porcelain) ]] || fail "Use a clean checkout"
[[ $(git branch --show-current) == main ]] || fail "Deploy from main"
head=$(git rev-parse HEAD)
[[ $head == "$(gh api "repos/$repo/commits/main" --jq .sha)" ]] || fail "Update main first"
previous=$(running)
[[ $previous =~ ^$service:([a-f0-9]{40}|[0-9]+)$ ]] || fail "Expected one running $service image"
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
if [[ $mode == deploy ]]; then
  # A docs-only or unrelated merge must not hide an outstanding app release.
  sha=$(git log -1 --first-parent --format=%H -- "apps/$app" compose.yaml scripts data .github/workflows)
  pr=$(gh api "repos/$repo/commits/$sha/pulls" --jq \
    ".[] | select(.base.ref==\"main\" and .merged_at and .merge_commit_sha==\"$sha\") | .head.sha")
  [[ $pr =~ ^[0-9a-f]{40}$ ]] || fail "No unique merged pull request"
  verified_run() {
    gh run list -R "$repo" --workflow "$1" --event "$2" --commit "$3" --limit 1 \
      --json databaseId,conclusion --jq '.[0] | select(.conclusion == "success") | .databaseId'
  }
  [[ $(verified_run check.yml pull_request "$pr") =~ ^[0-9]+$ ]] || fail "PR check missing or failed"
  run=$(verified_run release.yml push "$sha")
  [[ $run =~ ^[0-9]+$ ]] || fail "Release missing or failed"
  gh run download "$run" -R "$repo" -n "commerce-$sha" -D "$dir"
  image=$service:$sha
  # Kiri omits labels from image inspect. Read the original OCI config instead.
  archive="$dir/$app.tar"
  config=$(tar -xOf "$archive" manifest.json | jq -er 'select(length == 1) | .[0].Config')
  tar -xOf "$archive" "$config" > "$dir/config.json"
  digest="sha256:$(shasum -a 256 "$dir/config.json" | cut -d' ' -f1)"
  [[ $digest == "$(cat "$dir/$app.id")" ]] || fail "Image ID mismatch"
  jq -e --arg sha "$sha" '.os == "linux" and .architecture == "arm64" and
    .config.Labels["org.opencontainers.image.revision"] == $sha' "$dir/config.json" >/dev/null \
    || fail "Wrong platform or revision"
  docker load -i "$archive"
  [[ $(docker image inspect "$image" --format '{{.Id}}') == "$digest" ]] || fail "Loaded image ID mismatch"
  scripts/security.sh image "$image"
else
  # Only the previous image recorded before the most recent attempted switch.
  record=$(cluster exec -T "$service" cat /data/previous-release)
  read -r image expected <<<"$record"
  [[ $expected == "$previous" && $image =~ ^$service:([a-f0-9]{40}|[0-9]+)$ ]] || fail "No matching rollback record"
  digest=rollback
fi
[[ "$image" != "$previous" ]] || fail "Already running $image"
echo "$previous -> $image ($digest)"
read -r -p "Confirm database compatibility and type $service to proceed: " answer
[[ $answer == "$service" ]] || fail "Cancelled"
[[ $previous == "$(running)" ]] || fail "Running service changed"
[[ -n "$token" || -n ${COMMERCE_SSH:-} ]] || fail "Set MSTACK_ADMIN_TOKEN or COMMERCE_SSH"
if [[ $mode == deploy ]]; then cluster image push "$image"; fi
if [[ -n "$token" ]]; then
  backup=$(MSTACK_ADMIN_TOKEN="$token" node scripts/snapshot.mjs "$app")
  read -r path bytes <<<"$backup"
  [[ $(cluster exec -T "$service" stat -c %s "$path") == "$bytes" ]] || fail "Snapshot size mismatch"
fi
cluster exec -T "$service" sh -c 'echo "$1 $2" > /data/previous-release' sh "$previous" "$image"
if [[ -z "$token" ]]; then path=$(scripts/cold-backup.sh "$app"); fi
unset token
echo "Verified $path"
case "$app" in
  pim) export PIM_VERSION=${image#*:} ;;
  inventory) export INVENTORY_VERSION=${image#*:} ;;
  order) export ORDER_VERSION=${image#*:} ;;
esac
log_release() {
  local line
  line="$(date -u +%FT%TZ) $previous $image $digest $path $1"
  echo "$line"
  cluster exec -T "$service" sh -c 'echo "$1" >> /data/releases.log' sh "$line"
}
trap 'log_release failed || true' ERR
cluster deploy --no-build -y "$service"
[[ "$(running)" == "$image" ]] || { log_release failed; fail "Running image mismatch"; }
curl -fsS --retry 6 --retry-all-errors --max-time 10 "https://$service.headcodecms.com/health" | jq -e '.ok == true'
env -u PIM_SECRET -u CMS_SECRET -u STOREFRONT_KEY -u MSTACK_ADMIN_TOKEN node scripts/smoke.mjs
trap - ERR
log_release healthy
