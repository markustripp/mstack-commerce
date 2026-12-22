#!/bin/sh
# No arguments on the host. With --images TAG, test candidates without live containers.
set -eu
cd "$(dirname "$0")/../.."
dir=$(mktemp -d)
urls=$(mktemp)
container=
pg=
net=
cleanup() {
  if [ -n "$container" ]; then docker rm -v "$container" >/dev/null 2>&1 || true; fi
  if [ -n "$pg" ]; then docker rm -f -v "$pg" >/dev/null 2>&1 || true; fi
  if [ -n "$net" ]; then docker network rm "$net" >/dev/null 2>&1 || true; fi
  rm -rf "$dir"
  rm -f "$urls"
}
trap cleanup EXIT
mkdir "$dir/bin"
pg_image=$(scripts/image.sh postgres)
if [ "$#" -gt 0 ]; then
  [ "$#" = 2 ] && [ "$1" = --images ] && [ -n "${2:-}" ] || exit 2
  auth=$(scripts/image.sh auth)
else
  auth_name=$(docker ps --filter name=commerce-auth --format '{{.Names}}' | head -1)
  [ -n "$auth_name" ] || { echo "Expected running commerce-auth container" >&2; exit 1; }
  auth=$(docker inspect --format '{{.Image}}' "$auth_name")
fi
if [ -n "${CI:-}${RELEASE_DIR:-}" ]; then
  unset PIM_IMAGE INVENTORY_IMAGE ORDER_IMAGE
fi
for app in cms hub pim inventory order; do
  case $app in cms) bin=headcode;; hub) bin=mstack-hub;; *) bin=commerce-$app;; esac
  if [ "$#" -gt 0 ]; then
    case $app in
      cms|hub) image=$(scripts/image.sh "$app") ;;
      pim) image=${PIM_IMAGE:-commerce-pim:$2} ;;
      inventory) image=${INVENTORY_IMAGE:-commerce-inventory:$2} ;;
      order) image=${ORDER_IMAGE:-commerce-order:$2} ;;
    esac
    container=$(docker create --pull=never "$image")
    name=$container
  else
    name=$(docker ps --filter name=commerce-$app --format '{{.Names}}' | head -1)
    [ -n "$name" ] || { echo "Expected running commerce-$app container" >&2; exit 1; }
  fi
  docker cp "$name:/usr/local/bin/$bin" "$dir/bin/$bin"
  if [ "$app" = cms ]; then docker cp "$name:/etc/ssl/certs/ca-certificates.crt" "$dir/ca.crt"; fi
  if [ -n "$container" ]; then docker rm -v "$container" >/dev/null; container=; fi
done
cp data/*.json scripts/isolated/combined.mjs scripts/isolated/stack.sh "$dir/"
sed 's|"health_url": "[^"]*"|"health_url": ""|g;s|https://commerce-pim.headcodecms.com|http://localhost:3123|g;s|https://commerce-cms.headcodecms.com|http://localhost:3122|g;s|https://commerce-order.headcodecms.com|http://localhost:3124|g;s|https://commerce-inventory.headcodecms.com|http://localhost:3125|g' data/hub.json > "$dir/hub.json"
chmod -R a+rX "$dir"

# Internal bridge network isolates the stack from the internet and host databases.
net="commerce-isolated-$$"
docker network create --internal "$net" >/dev/null
password() { od -An -tx1 -N16 /dev/urandom | tr -d ' \n'; }
pg=$(docker run -d --network "$net" --network-alias postgres \
  --tmpfs /var/lib/postgresql:rw \
  -e POSTGRES_USER=postgres \
  -e POSTGRES_PASSWORD="$(password)" \
  -e POSTGRES_DB=postgres \
  "$pg_image" -c fsync=off -c synchronous_commit=off -c full_page_writes=off)

i=0
until docker exec "$pg" pg_isready -h 127.0.0.1 -U postgres -d postgres >/dev/null 2>&1; do
  i=$((i + 1))
  if [ "$i" -ge 60 ]; then
    docker logs "$pg" >&2 || true
    echo "Isolated PostgreSQL 19 did not become ready" >&2
    exit 1
  fi
  sleep 0.5
done

sql() { docker exec -i "$pg" psql -X -q -U postgres -d "$1" -v ON_ERROR_STOP=1; }
sql postgres <<'SQL'
CREATE DATABASE auth;
CREATE DATABASE hub;
CREATE DATABASE apps;
REVOKE ALL ON DATABASE auth, hub, apps, postgres, template1 FROM PUBLIC;
SQL

for svc in auth hub cms pim inventory order; do
  case $svc in
    auth|hub) db=$svc; schema=public ;;
    *) db=apps; schema=app_$svc ;;
  esac
  owner=$(password)
  runtime=$(password)
  sql "$db" <<SQL
CREATE ROLE migrate_${svc} LOGIN PASSWORD '$owner';
CREATE ROLE runtime_${svc} LOGIN PASSWORD '$runtime' NOINHERIT CONNECTION LIMIT 12;
GRANT CONNECT ON DATABASE $db TO migrate_${svc}, runtime_${svc};
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
CREATE SCHEMA IF NOT EXISTS $schema;
ALTER ROLE migrate_${svc} IN DATABASE $db SET search_path = $schema;
ALTER ROLE runtime_${svc} IN DATABASE $db SET search_path = $schema;
GRANT USAGE, CREATE ON SCHEMA $schema TO migrate_${svc};
GRANT USAGE ON SCHEMA $schema TO runtime_${svc};
ALTER DEFAULT PRIVILEGES FOR ROLE migrate_${svc} IN SCHEMA $schema
  GRANT SELECT, INSERT, UPDATE, DELETE ON TABLES TO runtime_${svc};
ALTER DEFAULT PRIVILEGES FOR ROLE migrate_${svc} IN SCHEMA $schema
  GRANT USAGE, SELECT ON SEQUENCES TO runtime_${svc};
DO \$\$
BEGIN
  IF has_schema_privilege('runtime_${svc}', '$schema', 'CREATE')
     OR has_database_privilege('runtime_${svc}', '$db', 'CREATE') THEN
    RAISE EXCEPTION 'runtime_${svc} has DDL privileges';
  END IF;
END \$\$;
SQL
  key=$(echo "$svc" | tr '[:lower:]' '[:upper:]')
  echo "${key}_MIGRATE_URL=postgresql://migrate_${svc}:$owner@postgres:5432/$db" >> "$urls"
  echo "${key}_DATABASE_URL=postgresql://runtime_${svc}:$runtime@postgres:5432/$db" >> "$urls"
done

sql apps <<'SQL'
DO $$
BEGIN
  IF EXISTS (
    SELECT 1 FROM pg_roles r CROSS JOIN pg_namespace n
    WHERE r.rolname IN ('runtime_cms','runtime_inventory','runtime_pim','runtime_order')
      AND n.nspname IN ('app_cms','app_inventory','app_pim','app_order')
      AND n.nspname <> replace(r.rolname, 'runtime_', 'app_')
      AND has_schema_privilege(r.oid, n.oid, 'USAGE')
  ) THEN RAISE EXCEPTION 'another app schema is accessible'; END IF;
END $$;
SQL
echo "PASS restricted runtime roles"

docker run --network "$net" --pull=never --rm --tmpfs /tmp:rw,mode=1777 \
  -e SSL_CERT_FILE=/check/ca.crt -v "$dir:/check:ro" --env-file "$urls" \
  "$auth" sh /check/stack.sh
