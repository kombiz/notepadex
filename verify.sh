#!/usr/bin/env bash
# What a change must pass before it is merged or sent upstream (fork only; see
# AGENTS.md). Runs in the sandbox of .devcontainer/Dockerfile. No arguments.
set -uo pipefail
cd "$(dirname "$0")" || exit 1

export CARGO_HOME=/usr/local/cargo RUSTUP_HOME=/usr/local/rustup
export PATH="$CARGO_HOME/bin:$PATH"
# as in the Dockerfile, or the dependencies are compiled again
export CARGO_TARGET_DIR=/opt/target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_TERM_COLOR=never NEXTEST_HIDE_PROGRESS_BAR=1
# root made them in the image, E2B runs this as another user, and some build
# scripts change the permissions of their files
if [ ! -O "$CARGO_TARGET_DIR" ]; then
  sudo chown -R "$(id -u):$(id -g)" "$CARGO_TARGET_DIR" "$CARGO_HOME" || exit 1
fi
# The files arrive with old times. Cargo would take the crates of this
# repository for the ones compiled in the image, and test those instead.
find . -type f -exec touch {} + || exit 1
mkdir -p artifacts/shots
export NEX_SHOTS="$PWD/artifacts/shots"

failed=0
step() {
  echo "=== $1"
  shift
  "$@" || { echo "=== FAILED: $*"; failed=1; }
}
step "Formatting" cargo fmt --all -- --check
step "Tests" cargo nextest run --config-file .devcontainer/nextest.toml --profile verify \
  --workspace --all-targets --locked --status-level fail --final-status-level fail \
  -E 'not (binary_id(nex-cell::cell) | binary_id(nex-damaged::readers))'
# these two have a main of their own, which nextest cannot list
step "Tests of the locked-down process" cargo test --locked -p nex-cell --test cell
step "Tests with damaged files" cargo test --locked -p nex-damaged --test readers
step "Report" python3 .devcontainer/report.py artifacts
step "Clippy" cargo clippy --workspace --all-targets --locked -- -D warnings
# the web app; the C headers of the grammars, as in upstream's CI
export CFLAGS_wasm32_unknown_unknown="-I$PWD/crates/nex-syntax/wasm/include"
step "Clippy (web app)" cargo clippy -p notepadex --target wasm32-unknown-unknown --locked -- -D warnings
exit "$failed"
