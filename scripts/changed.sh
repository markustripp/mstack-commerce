#!/usr/bin/env bash
# Pass a base revision, or omit it to check the whole repo.
set -euo pipefail
cd "$(dirname "$0")/.."
all() { for dir in apps/*/; do basename "$dir"; done; }
if [[ -z ${1:-} || $1 =~ ^0+$ ]]; then all; exit; fi
git diff --name-only --no-renames "$1" HEAD -- | while IFS= read -r path; do
  case "$path" in
    apps/*/*)
      app=${path#apps/}; app=${app%%/*}
      [[ "$app" =~ ^[a-z][a-z0-9-]*$ ]] || exit 2
      if [[ -d apps/$app ]]; then echo "$app"; else all; fi ;;
    shopify/*) echo shopify ;;
    docs/*|*.md) ;;
    *) all ;;
  esac
done | sort -u
