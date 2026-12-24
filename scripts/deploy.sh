#!/usr/bin/env bash
# Manual operator step. The CI runner has no access to the cluster.
set -euo pipefail
cd "$(dirname "$0")/.."
fail() { echo "$*" >&2; exit 1; }
app=${1:-}
mode=${2:-deploy}
case "$app" in pim|inventory|order) ;; *) fail "Usage: scripts/deploy.sh pim|inventory|order [--rollback]";; esac
[[ $# -le 2 && ($mode == deploy || $mode == --rollback) ]] || fail "Invalid arguments"

# Only the host has migration credentials. Deploy with the reviewed upstream pins.
AUTH_IMAGE=$(scripts/image.sh auth --pinned)
HUB_IMAGE=$(scripts/image.sh hub --pinned)
CMS_IMAGE=$(scripts/image.sh cms --pinned)
export AUTH_IMAGE HUB_IMAGE CMS_IMAGE
pg_dir=${MSTACK_PG_DIR:-/etc/mstack-postgres}
net=${MSTACK_NETWORK:-uncloud}
[[ $pg_dir =~ ^/[a-zA-Z0-9._/-]+$ && $net =~ ^[a-zA-Z0-9._-]+$ ]] || fail "Invalid PostgreSQL path or network"

host=${COMMERCE_SSH:?Set COMMERCE_SSH to the Commerce host}
backup_script=${COMMERCE_BACKUP_SCRIPT:?Set COMMERCE_BACKUP_SCRIPT to the host path of mstack/infra/postgres/backup.sh}
[[ $backup_script =~ ^/[a-zA-Z0-9._/-]+$ ]] || fail "Invalid backup script path"
ssh_args=(-o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=10)
if [[ -n ${COMMERCE_SSH_KEY:-} ]]; then ssh_args+=(-i "$COMMERCE_SSH_KEY"); fi
ssh_host() { ssh "${ssh_args[@]}" -- "$host" "$@"; }

repo=markustripp/mstack-commerce
service=commerce-$app
state_dir=/var/lib/commerce/releases
cluster() { uc -c commerce "$@"; }
running() { cluster ps | awk -v s="$service" '$1 == s { print $3 }'; }

docker compose config -q
[[ -z $(git status --porcelain) ]] || fail "Use a clean checkout"
[[ $(git branch --show-current) == main ]] || fail "Deploy from main"
head=$(git rev-parse HEAD)
[[ $head == "$(gh api "repos/$repo/commits/main" --jq .sha)" ]] || fail "Update main first"
previous=$(running)
[[ $previous =~ ^$service:[a-f0-9]{40}$ ]] || fail "Expected one running $service image"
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
  # Only the previous image recorded on the host before the most recent attempted switch.
  record=$(ssh_host bash -se -- "$state_dir" "$service" <<'REMOTE'
set -euo pipefail
cat "$1/$2.previous"
REMOTE
  )
  read -r image expected <<<"$record"
  [[ $expected == "$previous" && $image =~ ^$service:[a-f0-9]{40}$ ]] || fail "No matching rollback record"
  digest=rollback
fi

[[ "$image" != "$previous" ]] || fail "Already running $image"
echo "$previous -> $image ($digest)"
read -r -p "Confirm database compatibility and type $service to proceed: " answer
[[ $answer == "$service" ]] || fail "Cancelled"
[[ $previous == "$(running)" ]] || fail "Running service changed"

if [[ $mode == deploy ]]; then cluster image push "$image"; fi

# Central PostgreSQL 19 backup via mstack/infra/postgres/backup.sh on the host.
backup_ref=$(ssh_host bash -se -- "$backup_script" <<'REMOTE'
set -euo pipefail
script=$1
test -f "$script" && test -x "$script"
dest=$("$script")
test -s "$dest/SHA256SUMS"
(cd "$dest"; sha256sum --check SHA256SUMS >&2)
basename "$dest"
REMOTE
)
[[ $backup_ref =~ ^pg-backup-[0-9]{8}T[0-9]{6}Z$ ]] || fail "Invalid backup reference"
echo "Verified backup: $backup_ref"

if [[ $mode == deploy ]]; then
  ssh_host bash -se -- "$net" "$pg_dir" "$app" "$image" <<'REMOTE'
set -euo pipefail
docker run --pull=never --rm --network "$1" --env-file "$2/migrate_$3.env" "$4" "commerce-$3" --migrate
REMOTE
fi

ssh_host bash -se -- "$state_dir" "$service" "$previous" "$image" <<'REMOTE'
set -euo pipefail
umask 077
mkdir -p "$1"
printf '%s %s\n' "$3" "$4" > "$1/$2.previous"
REMOTE

case "$app" in
  pim) export PIM_VERSION=${image#*:} ;;
  inventory) export INVENTORY_VERSION=${image#*:} ;;
  order) export ORDER_VERSION=${image#*:} ;;
esac

log_release() {
  local line
  line="$(date -u +%FT%TZ) $previous $image $digest $backup_ref $1"
  echo "$line"
  # SSH joins command arguments with spaces. Send the record unchanged on stdin.
  printf '%s\n' "$line" | ssh_host "umask 077; cat >> '$state_dir/$service.log'"
}

trap 'log_release failed || true' ERR
cluster deploy --no-build -y "$service"
[[ "$(running)" == "$image" ]] || { log_release failed; fail "Running image mismatch"; }
curl -fsS --retry 6 --retry-all-errors --max-time 10 "https://$service.headcodecms.com/health" | jq -e '.ok == true'
env -u PIM_SECRET -u CMS_SECRET -u STOREFRONT_KEY node scripts/smoke.mjs
trap - ERR
log_release healthy
