#!/bin/sh
set -eu
export PATH="/check/bin:$PATH"
export AUTH_URL=http://localhost:3121 AUTH_ISSUERS=http://localhost:3121/api/auth MSTACK_HUB_URL=http://localhost:3120
export AUTH_DB_PATH=/tmp/auth.db MSTACK_HUB_SECRET="$(node -p "crypto.randomBytes(32).toString('hex')")" BETTER_AUTH_SECRET="$(node -p "crypto.randomBytes(32).toString('hex')")"
export MCP_RESOURCES=http://localhost:3120/mcp,http://localhost:3122/mcp,http://localhost:3123/mcp,http://localhost:3124/mcp,http://localhost:3125/mcp
export HOST=127.0.0.1 MSTACK_BACKUP_INTERVAL_MINS=0 RUST_LOG=warn
MSTACK_DATA_DIR=/tmp/hub mstack-hub seed /check/hub.json
MSTACK_DATA_DIR=/tmp/cms headcode schema /check/cms.schema.json
MSTACK_DATA_DIR=/tmp/cms headcode seed /check/cms.seed.json
PORT=3120 MSTACK_URL=$MSTACK_HUB_URL MSTACK_DATA_DIR=/tmp/hub mstack-hub >/tmp/hub-log 2>&1 &
PORT=3122 HEADCODE_URL=http://localhost:3122 MSTACK_DATA_DIR=/tmp/cms headcode >/tmp/cms-log 2>&1 &
PORT=3123 MSTACK_URL=http://localhost:3123 MSTACK_DATA_DIR=/tmp/pim commerce-pim >/tmp/pim-log 2>&1 &
PORT=3124 MSTACK_URL=http://localhost:3124 MSTACK_DATA_DIR=/tmp/order commerce-order >/tmp/order-log 2>&1 &
PORT=3125 MSTACK_URL=http://localhost:3125 MSTACK_DATA_DIR=/tmp/inventory commerce-inventory >/tmp/inventory-log 2>&1 &
PORT=3121 node /app/server.mjs >/tmp/auth-log 2>&1 &
sleep 3
node --dns-result-order=ipv4first /check/combined.mjs
