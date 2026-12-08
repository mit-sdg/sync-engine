#!/usr/bin/env bash
# Temporary Commons frontend demo. Run from this worktree or invoke by absolute path.
set -euo pipefail
umask 077

demo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
repo=$(cd -- "$demo/../../.." && pwd)
scratch=/mnt/dev-temporary/sync-engine/scratch/demo
export CARGO_TARGET_DIR=/mnt/dev-temporary/sync-engine/targets/demo
export PATH="$HOME/.local/node-v24.19.0/bin:$PATH"
export TMPDIR="$scratch/tmp" BUN_INSTALL_CACHE_DIR="$scratch/bun-cache" NEXT_TELEMETRY_DISABLED=1
cargo="$HOME/.cargo/bin/cargo"
frontend_port=${DEMO_FRONTEND_PORT:-3100}
forum_port=${DEMO_FORUM_PORT:-8300}
export DEMO_SHIM_PORT=${DEMO_SHIM_PORT:-4300}
export FORUM_ORIGIN="http://127.0.0.1:$forum_port"
frontend_origin="http://localhost:$frontend_port"

for port in "$frontend_port" "$forum_port" "$DEMO_SHIM_PORT"; do
    if ss -Hlt "sport = :$port" | grep -q .; then
        printf 'Port %s is already listening. Stop its process or pick a different DEMO_*_PORT.\n' "$port" >&2
        exit 1
    fi
done

mkdir -p "$TMPDIR" "$BUN_INSTALL_CACHE_DIR" "$scratch/commons"
# The source tree is read-only. Keep only dependencies and Next's cache between runs.
rsync -a --delete --exclude=.git --exclude=node_modules --exclude=.next --exclude='.env*' \
    "$HOME/Dev/commons/" "$scratch/commons/"
run=$(mktemp -d "$scratch/run.XXXXXXXX")
printf 'Demo logs and data are in %s\n' "$run"

pids=()
cleanup() {
    if (("${#pids[@]}")); then
        kill "${pids[@]}" 2>/dev/null || true
        wait "${pids[@]}" 2>/dev/null || true
    fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

wait_ready() {
    local pid=$1 url=$2 log=$3
    local deadline=$((SECONDS + 180))
    shift 3
    while ((SECONDS < deadline)); do
        if ! kill -0 "$pid" 2>/dev/null; then break; fi
        if curl --fail --silent --max-time 2 "$@" "$url" >/dev/null; then return; fi
        sleep 1
    done
    printf 'Startup failed at %s. See %s\n' "$url" "$log" >&2
    tail -40 "$log" >&2
    return 1
}

(
    cd "$scratch/commons"
    bun install --frozen-lockfile
    cd frontend
    bun install --frozen-lockfile
) >"$run/install.log" 2>&1 &
install_pid=$!
pids+=("$install_pid")

cd "$repo"
"$cargo" build --locked -p forum --bin serve

# Build the standalone account bootstrap without changing the forum's Cargo manifest.
seed_project="$scratch/seed-project"
mkdir -p "$seed_project"
cat > "$seed_project/Cargo.toml" <<MANIFEST
[package]
name = "forum-demo-accounts"
version = "0.1.0"
edition = "2024"

[[bin]]
name = "forum-demo-accounts"
path = "$demo/seed-accounts.rs"

[dependencies]
forum = { path = "$repo/example-apps/forum" }
engine = { path = "$repo/crates/engine" }
persistence = { path = "$repo/crates/persistence" }
MANIFEST
cp "$repo/Cargo.lock" "$seed_project/Cargo.lock"
"$cargo" build --offline --manifest-path "$seed_project/Cargo.toml"
bun "$demo/seed.ts" --accounts | "$CARGO_TARGET_DIR/debug/forum-demo-accounts" "$run/store" > "$run/accounts.log"

env -u FORUM_IN_MEMORY -u FORUM_SETUP_VERIFIER FORUM_ALLOWED_ORIGINS= \
    FORUM_CREATE_STORE=1 FORUM_DATA_DIR="$run/store" FORUM_BIND="127.0.0.1:$forum_port" \
    FORUM_PUBLIC_ORIGIN="$frontend_origin" "$CARGO_TARGET_DIR/debug/serve" >"$run/forum.log" 2>&1 &
forum_pid=$!
pids+=("$forum_pid")
wait_ready "$forum_pid" "$FORUM_ORIGIN/health/ready" "$run/forum.log"
bun "$demo/seed.ts"

bun "$demo/shim.ts" >"$run/shim.log" 2>&1 &
shim_pid=$!
pids+=("$shim_pid")
shim_origin="http://127.0.0.1:$DEMO_SHIM_PORT"
wait_ready "$shim_pid" "$shim_origin/api/forum" "$run/shim.log" --json '{}'

if ! wait "$install_pid"; then
    cat "$run/install.log" >&2
    exit 1
fi
pids=("${pids[@]:1}")
(
    cd "$scratch/commons/frontend"
    export BACKEND_ORIGIN="$shim_origin"
    exec node ./node_modules/next/dist/bin/next dev --webpack --hostname localhost --port "$frontend_port"
) >"$run/frontend.log" 2>&1 &
frontend_pid=$!
pids+=("$frontend_pid")
wait_ready "$frontend_pid" "$frontend_origin/api/forum" "$run/frontend.log" --json '{}'
wait_ready "$frontend_pid" "$frontend_origin/login" "$run/frontend.log" --max-time 90
wait_ready "$frontend_pid" "$frontend_origin/" "$run/frontend.log" --max-time 90

printf '\nCommons forum demo: %s\n\n' "$frontend_origin"
bun "$demo/seed.ts" --accounts | while IFS=$'\t' read -r user password name email; do
    printf '  %-8s %s (%s)\n' "$user" "$password" "$name"
done
printf '  maya is the administrator. Press Ctrl-C to stop.\n\n'

wait -n "$forum_pid" "$shim_pid" "$frontend_pid"
