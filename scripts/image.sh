#!/usr/bin/env bash
# Resolve upstream images without loading credentials or evaluating an env file.
set -euo pipefail
case ${1:-} in
  auth) var=AUTH_IMAGE; repo=markustripp/mstack-auth ;;
  hub) var=HUB_IMAGE; repo=markustripp/mstack-hub ;;
  cms) var=CMS_IMAGE; repo=headcodecms/headcode ;;
  postgres) echo postgres:19-bookworm; exit ;;
  *) exit 2 ;;
esac
image=${!var:-}
if [[ -z $image || -n ${CI:-}${RELEASE_DIR:-} || ${2:-} == --pinned ]]; then
  image=$(sed -n "s/^$var=//p" "$(dirname "$0")/images.env")
  [[ $image == "ghcr.io/$repo"* && ${image#"ghcr.io/$repo"} =~ ^(:[a-f0-9]{40}|@sha256:[a-f0-9]{64})$ ]] ||
    { echo "Pin $var for ghcr.io/$repo in scripts/images.env" >&2; exit 1; }
fi
printf '%s\n' "$image"
