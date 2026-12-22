#!/usr/bin/env bash
# Single-host maintenance window. Success leaves the old writer stopped for uc deploy.
set -euo pipefail
app=${1:-}
case "$app" in auth|hub|cms|pim|inventory|order) ;; *) exit 2;; esac
service="commerce-$app"
host=${COMMERCE_SSH:?Set the SSH destination of the single Commerce VM}
ssh_args=(-o BatchMode=yes -o StrictHostKeyChecking=yes -o ConnectTimeout=10)
if [[ -n ${COMMERCE_SSH_KEY:-} ]]; then ssh_args+=(-i "$COMMERCE_SSH_KEY"); fi
id=$(uc -c commerce ps | awk -v s="$service" '$1 == s { print $2 }')
[[ $id =~ ^[0-9a-f]{12,64}$ ]] || { echo "Expected one running $service" >&2; exit 1; }
volume="commerce_${app}_data"
remote_id=$(ssh "${ssh_args[@]}" -- "$host" "docker ps -q --filter volume=$volume")
[[ "$remote_id" == "$id" ]] || { echo "Wrong machine or volume" >&2; exit 1; }
uc -c commerce stop "$service" >&2
trap 'uc -c commerce start "$service" >&2' ERR
ssh "${ssh_args[@]}" -- "$host" bash -se -- "$volume" <<'REMOTE'
set -eu
umask 077
volume=$1
src=$(docker volume inspect --format '{{.Mountpoint}}' "$volume")
test -z "$(docker ps -q --filter volume="$volume")"
test -n "$(find "$src" -maxdepth 1 -name '*.db' -size +0c -print -quit)"
mkdir -p /var/backups/commerce
dest=/var/backups/commerce/$volume-$(date -u +%Y%m%dT%H%M%SZ).tar
test ! -e "$dest"
tar -C "$src" -cf "$dest" .
tar -C "$src" -df "$dest"
test -z "$(docker ps -q --filter volume="$volume")"
echo "$dest"
REMOTE
