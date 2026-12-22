#!/bin/sh
# Resolve the three upstream image pins without expanding Compose secrets.
set -eu
case "$1" in auth|hub|cms) ;; *) exit 2;; esac
image=$(awk -v key="commerce-$1:" '$1 == key { found=1 } found && $1=="image:" { print $2; exit }' compose.yaml)
case "$image" in
  ghcr.io/*) echo "$image";;
  *) exit 1;;
esac
