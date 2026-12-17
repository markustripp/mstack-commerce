#!/bin/sh
# Run once on the new host with all services stopped, from the project directory.
set -eu
hub=mstack-hub:22945e60108cd1c17b10912ac454623fc401eb8a
cms=ghcr.io/headcodecms/headcode:6812a0a37167d620e7eb930b7c8a9337228cb58b
for volume in commerce_hub_data commerce_cms_data; do
  if docker ps -q --filter volume="$volume" | grep -q .; then echo "$volume in use"; exit 1; fi
  docker volume create "$volume"
done
seed() {
  docker run --rm --network none -e MSTACK_DATA_DIR=/data -v "$1:/data" -v "$PWD/data:/seed:ro" "$2" "$3" "$4" "/seed/$5"
}
seed commerce_hub_data "$hub" mstack-hub seed hub.json
seed commerce_cms_data "$cms" headcode schema cms.schema.json
seed commerce_cms_data "$cms" headcode seed cms.seed.json
