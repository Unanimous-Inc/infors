#!/usr/bin/env bash
# Exhaustive check of the get_bar invariant (all 256 u8 inputs).
#
# Exit codes:
#   0  invariant holds
#   1  invariant violated (regression: get_bar used to underflow at 108)
#   2  toolchain unavailable
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
cd "$REPO_ROOT"

# This machine manages Rust through mise; a cargo shim may exist without a
# toolchain, so probe that cargo actually runs.
if command -v cargo >/dev/null 2>&1 && cargo --version >/dev/null 2>&1; then
  CARGO=(cargo)
elif command -v mise >/dev/null 2>&1; then
  CARGO=(mise exec rust@stable -- cargo)
else
  echo "error: no working cargo (and mise is unavailable)" >&2
  exit 2
fi

exec "${CARGO[@]}" test bar_invariant_holds_for_every_u8
