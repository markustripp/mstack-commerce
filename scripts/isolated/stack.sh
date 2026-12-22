#!/bin/sh
set -eu
export PATH="/check/bin:$PATH"
export AUTH_URL=http://localhost:3121 AUTH_ISSUERS=http://localhost:3121/api/auth MSTACK_HUB_URL=http://localhost:3120
export MSTACK_HUB_SECRET="$(node -p "crypto.randomBytes(32).toString('hex')")" BETTER_AUTH_SECRET="$(node -p "crypto.randomBytes(32).toString('hex')")"
export MCP_RESOURCES=http://localhost:3120/mcp,http://localhost:3122/mcp,http://localhost:3123/mcp,http://localhost:3124/mcp,http://localhost:3125/mcp
export HOST=127.0.0.1 RUST_LOG=warn
mkdir -p /tmp/hub /tmp/cms

# Run migrations explicitly with migration roles before starting least-privilege runtime processes.
DATABASE_URL="$AUTH_MIGRATE_URL" node /app/server.mjs --migrate
DATABASE_URL="$HUB_MIGRATE_URL" mstack-hub --migrate
DATABASE_URL="$CMS_MIGRATE_URL" MSTACK_DATA_DIR=/tmp/cms headcode --migrate
DATABASE_URL="$PIM_MIGRATE_URL" commerce-pim --migrate
DATABASE_URL="$ORDER_MIGRATE_URL" commerce-order --migrate
DATABASE_URL="$INVENTORY_MIGRATE_URL" commerce-inventory --migrate

unset AUTH_MIGRATE_URL HUB_MIGRATE_URL CMS_MIGRATE_URL PIM_MIGRATE_URL ORDER_MIGRATE_URL INVENTORY_MIGRATE_URL
DATABASE_URL="$HUB_DATABASE_URL" MSTACK_DATA_DIR=/tmp/hub mstack-hub seed /check/hub.json
DATABASE_URL="$CMS_DATABASE_URL" MSTACK_DATA_DIR=/tmp/cms headcode schema /check/cms.schema.json
DATABASE_URL="$CMS_DATABASE_URL" MSTACK_DATA_DIR=/tmp/cms headcode seed /check/cms.seed.json

PORT=3120 MSTACK_URL=$MSTACK_HUB_URL MSTACK_DATA_DIR=/tmp/hub DATABASE_URL="$HUB_DATABASE_URL" mstack-hub >/tmp/hub-log 2>&1 &
PORT=3122 HEADCODE_URL=http://localhost:3122 MSTACK_DATA_DIR=/tmp/cms DATABASE_URL="$CMS_DATABASE_URL" headcode >/tmp/cms-log 2>&1 &
PORT=3123 MSTACK_URL=http://localhost:3123 DATABASE_URL="$PIM_DATABASE_URL" commerce-pim >/tmp/pim-log 2>&1 &
PORT=3124 MSTACK_URL=http://localhost:3124 DATABASE_URL="$ORDER_DATABASE_URL" commerce-order >/tmp/order-log 2>&1 &
PORT=3125 MSTACK_URL=http://localhost:3125 DATABASE_URL="$INVENTORY_DATABASE_URL" commerce-inventory >/tmp/inventory-log 2>&1 &
PORT=3121 DATABASE_URL="$AUTH_DATABASE_URL" node /app/server.mjs >/tmp/auth-log 2>&1 &

dump_logs() {
  for f in /tmp/*-log; do
    [ "$f" != /tmp/auth-log ] || continue # Contains one-time sign-in links.
    [ -f "$f" ] || continue
    echo "=== $f ===" >&2
    cat "$f" >&2 || true
  done
}

node --input-type=module -e '
const ports = [3120, 3121, 3122, 3123, 3124, 3125];
const deadline = Date.now() + 30000;
for (const port of ports) {
  let ok = false;
  while (Date.now() < deadline) {
    try {
      const r = await fetch(`http://127.0.0.1:${port}/health`, { signal: AbortSignal.timeout(1000) });
      if (r.ok) { ok = true; break; }
    } catch {}
    await new Promise((r) => setTimeout(r, 200));
  }
  if (!ok) {
    console.error(`Service on port ${port} did not become healthy`);
    process.exit(1);
  }
}
' || { dump_logs; exit 1; }

node --dns-result-order=ipv4first /check/combined.mjs || { dump_logs; exit 1; }
