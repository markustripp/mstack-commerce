#!/bin/sh
# On the Commerce host, from the project root. Copy only the binaries and public fixtures.
set -eu
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir "$dir/bin"
for app in cms hub pim; do
  name=$(docker ps --filter name=commerce-$app --format '{{.Names}}'|head -1)
  case $app in cms)bin=headcode;;hub)bin=mstack-hub;;pim)bin=commerce-pim;;esac
  docker cp "$name:/usr/local/bin/$bin" "$dir/bin/$bin"
done
cp data/*.json scripts/isolated/combined.mjs scripts/isolated/stack.sh "$dir/"
sed -i 's|https://commerce-pim.headcodecms.com|http://localhost:3123|g;s|https://commerce-cms.headcodecms.com|http://localhost:3122|g;s|https://commerce-order.headcodecms.com|http://localhost:3124|g;s|https://commerce-inventory.headcodecms.com|http://localhost:3125|g' "$dir/hub.json"
chmod -R a+rX "$dir"
docker run --network none -v /etc/ssl/certs:/etc/ssl/certs:ro --rm --tmpfs /tmp:rw,mode=1777 -v "$dir:/check:ro" mstack-auth:demo-20261214-d9ba03f3 sh /check/stack.sh
