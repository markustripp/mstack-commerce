#!/bin/sh
# On the Commerce host, from the project root. Copy only the binaries and public fixtures.
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/bin"
for app in cms hub pim inventory order; do
  name=$(docker ps --filter name=commerce-$app --format '{{.Names}}'|head -1)
  case $app in cms)bin=headcode;;hub)bin=mstack-hub;;*)bin=commerce-$app;;esac
  docker cp "$name:/usr/local/bin/$bin" "$dir/bin/$bin"
done
cp data/*.json scripts/isolated/combined.mjs scripts/isolated/stack.sh "$dir/"
sed -i 's|"health_url": "[^"]*"|"health_url": ""|g;s|https://commerce-pim.headcodecms.com|http://localhost:3123|g;s|https://commerce-cms.headcodecms.com|http://localhost:3122|g;s|https://commerce-order.headcodecms.com|http://localhost:3124|g;s|https://commerce-inventory.headcodecms.com|http://localhost:3125|g' "$dir/hub.json"
chmod -R a+rX "$dir"
auth=$(docker inspect --format '{{.Image}}' "$(docker ps -q --filter volume=commerce_auth_data)")
docker run --network none -v /etc/ssl/certs:/etc/ssl/certs:ro --rm --tmpfs /tmp:rw,mode=1777 -v "$dir:/check:ro" "$auth" sh /check/stack.sh
