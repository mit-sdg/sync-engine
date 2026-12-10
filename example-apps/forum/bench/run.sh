#!/usr/bin/env bash
set -euo pipefail
umask 077

scratch=/mnt/dev-temporary/sync-engine/scratch/bench
export TMPDIR="$scratch/tmp"
export BUN_INSTALL_CACHE_DIR="$scratch/bun-cache"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/mnt/dev-temporary/sync-engine/targets/bench}"
export PATH="$HOME/.local/node-v24.19.0/bin:$HOME/.cargo/bin:$PATH"
mkdir -p "$TMPDIR" "$BUN_INSTALL_CACHE_DIR"
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
exec flock -n "$scratch/run.lock" taskset -c 4-7 bun --no-env-file run.ts "$@"
