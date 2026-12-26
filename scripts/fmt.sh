#!/usr/bin/env bash
# Formats the Rust files written in this fork. `scripts/fmt.sh --check` only
# reports, that is what CI runs.
#
# Files that come from upstream are left out on purpose: they are aligned with
# nightly-only rustfmt options, stable would strip that, and every sync with
# upstream would then conflict.
set -euo pipefail
cd "$(dirname "$0")/.."

# rustfmt follows `mod` lines, so gui/src/lib.rs covers the whole GUI crate.
rustfmt --edition 2024 "$@" \
  gui/build.rs \
  gui/src/main.rs \
  gui/src/lib.rs \
  daemon/src/ec/hram.rs \
  daemon/src/fan_boost.rs \
  daemon/src/legacy_state.rs \
  daemon/src/power_source.rs \
  ipc/examples/live_check.rs
