#!/usr/bin/env bash
# Same checks locally and in CI. Each app owns its lockfiles.
# Rust builds need no SQLx database env; cargo test uses TEST_DATABASE_URL.
set -euo pipefail
cd "$(dirname "$0")/.."
if (($# == 0)); then
  for dir in apps/*/; do ./scripts/check.sh "$(basename "$dir")"; done
  exit
fi
for app in "$@"; do (
  [[ "$app" =~ ^[a-z][a-z0-9-]*$ ]] || exit 2
  cd "apps/$app"
  if [[ -f Cargo.toml ]]; then
    : "${TEST_DATABASE_URL:?Set TEST_DATABASE_URL to a disposable PostgreSQL 19 database}"
    cargo fmt --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    [[ -d web ]] || exit 0
    cd web
  fi
  if [[ -f package-lock.json ]]; then
    npm ci --no-audit --no-fund
    npm run lint
    npm run typecheck
    npm run build
  elif [[ -f pnpm-lock.yaml ]]; then
    pnpm install --frozen-lockfile
    pnpm lint
    pnpm typecheck
    if [[ $app == shopify ]]; then
      STOREFRONT_KEY=fixture NODE_OPTIONS="--import=$PWD/../../scripts/isolated/storefront.mjs" pnpm exec next build
    else
      pnpm build
    fi
  else
    echo "Missing lockfile in $PWD" >&2
    exit 1
  fi
); done
