#!/usr/bin/env bash
# First install only, on the host after provision.sh. Keep app services stopped.
set -euo pipefail
cd "$(dirname "$0")/.."
net=${MSTACK_NETWORK:-uncloud}
dir=${MSTACK_PG_DIR:-/etc/mstack-postgres}
auth=$(scripts/image.sh auth --pinned)
hub=$(scripts/image.sh hub --pinned)
cms=$(scripts/image.sh cms --pinned)
: "${PIM_VERSION:?}" "${INVENTORY_VERSION:?}" "${ORDER_VERSION:?}"
if [[ -n $(docker ps -q --filter volume=commerce_cms_pg_data) ]]; then
  echo "commerce_cms_pg_data in use" >&2
  exit 1
fi

run() {
  local role=$1
  shift
  docker run --pull=never --rm --network "$net" --env-file "$dir/$role.env" "$@"
}
run migrate_auth "$auth" node /app/server.mjs --migrate
run migrate_hub "$hub" mstack-hub --migrate
run migrate_cms "$cms" headcode --migrate
run migrate_pim "commerce-pim:$PIM_VERSION" commerce-pim --migrate
run migrate_inventory "commerce-inventory:$INVENTORY_VERSION" commerce-inventory --migrate
run migrate_order "commerce-order:$ORDER_VERSION" commerce-order --migrate

docker volume create commerce_cms_pg_data >/dev/null
run runtime_hub -v "$PWD/data:/seed:ro" "$hub" mstack-hub seed /seed/hub.json
for cmd in schema seed; do
  run runtime_cms -v commerce_cms_pg_data:/data -v "$PWD/data:/seed:ro" \
    "$cms" headcode "$cmd" "/seed/cms.$cmd.json"
done
