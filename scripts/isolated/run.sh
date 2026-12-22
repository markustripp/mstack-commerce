#!/bin/sh
# No arguments on the host. With --images TAG, test candidates without live containers.
set -eu
cd "$(dirname "$0")/../.."
dir=$(mktemp -d)
container=
cleanup() {
  if [ -n "$container" ]; then docker rm -v "$container" >/dev/null; fi
  rm -rf "$dir"
}
trap cleanup EXIT
mkdir "$dir/bin"
if [ "$#" -gt 0 ]; then
  [ "$1" = --images ] && [ -n "${2:-}" ] || exit 2
  auth=$(scripts/image.sh auth)
else
  auth=$(docker inspect --format '{{.Image}}' "$(docker ps -q --filter volume=commerce_auth_data)")
fi
for app in cms hub pim inventory order; do
  case $app in cms) bin=headcode;; hub) bin=mstack-hub;; *) bin=commerce-$app;; esac
  if [ "$#" -gt 0 ]; then
    case $app in cms|hub) image=$(scripts/image.sh "$app");; *) image="commerce-$app:$2";; esac
    container=$(docker create "$image")
    name=$container
  else
    name=$(docker ps --filter name=commerce-$app --format '{{.Names}}' | head -1)
  fi
  docker cp "$name:/usr/local/bin/$bin" "$dir/bin/$bin"
  if [ "$app" = cms ]; then docker cp "$name:/etc/ssl/certs/ca-certificates.crt" "$dir/ca.crt"; fi
  if [ -n "$container" ]; then docker rm -v "$container" >/dev/null; container=; fi
done
cp data/*.json scripts/snapshot.mjs scripts/isolated/combined.mjs scripts/isolated/stack.sh "$dir/"
sed 's|"health_url": "[^"]*"|"health_url": ""|g;s|https://commerce-pim.headcodecms.com|http://localhost:3123|g;s|https://commerce-cms.headcodecms.com|http://localhost:3122|g;s|https://commerce-order.headcodecms.com|http://localhost:3124|g;s|https://commerce-inventory.headcodecms.com|http://localhost:3125|g' data/hub.json > "$dir/hub.json"
chmod -R a+rX "$dir"
docker run --network none --rm --tmpfs /tmp:rw,mode=1777 -e SSL_CERT_FILE=/check/ca.crt \
  -v "$dir:/check:ro" "$auth" sh /check/stack.sh
