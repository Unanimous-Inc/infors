#!/usr/bin/env bash
# Verification helper for infors.
#
# Builds once, drives the CLI in an isolated HOME/XDG directory, and stores
# evidence under target/verify-infors/evidence/ so proofs survive cleanup.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../../.." && pwd)"
BINARY="$REPO_ROOT/target/debug/infors"
EVIDENCE_ROOT="$REPO_ROOT/target/verify-infors/evidence"
SCRATCH_ROOT="$REPO_ROOT/target/verify-infors/scratch"

# This machine manages Rust through mise. A cargo *shim* may be on PATH even
# when no toolchain is activated, so probe that cargo actually runs.
if command -v cargo >/dev/null 2>&1 && cargo --version >/dev/null 2>&1; then
  CARGO=(cargo)
elif command -v mise >/dev/null 2>&1; then
  CARGO=(mise exec rust@stable -- cargo)
else
  echo "error: no working cargo (and mise is unavailable)" >&2
  exit 2
fi

usage() {
  cat <<'EOF'
Usage: verify.sh <command> [args]

Commands:
  build                    Compile the debug binary.
  doctor                   Read-only health check of the verification setup.
  run <name> [args...]     Run infors with args in an isolated HOME; save evidence.
  run-stdin <name> <file> [args...]
                           Run infors with <file> piped to stdin (ASCII logo).
  animate <name> [args...] Run --donut inside a tmux PTY for 2s; save a frame.
  evidence                 List captured evidence directories.
  cleanup                  Remove scratch dirs (evidence is kept).

Evidence: target/verify-infors/evidence/<timestamp>-<name>/
EOF
}

new_evidence() {
  local name="$1"
  local stamp
  stamp="$(date +%Y%m%d-%H%M%S)-$$"
  EVIDENCE_DIR="$EVIDENCE_ROOT/$stamp-$name"
  SCRATCH_DIR="$SCRATCH_ROOT/$stamp-$name"
  mkdir -p "$EVIDENCE_DIR" "$SCRATCH_DIR/config" "$SCRATCH_DIR/home"
  {
    echo "name: $name"
    echo "date: $(date -Is)"
    echo "commit: $(cd "$REPO_ROOT" && git rev-parse --short HEAD 2>/dev/null || echo unknown)"
    echo "binary: $BINARY"
  } >"$EVIDENCE_DIR/meta.txt"
}

build() {
  (cd "$REPO_ROOT" && "${CARGO[@]}" build)
}

doctor() {
  local failures=0

  if [[ -x "$BINARY" ]]; then
    echo "binary: ok ($("$BINARY" --version))"
  else
    echo "binary: MISSING - run 'verify.sh build'"
    failures=$((failures + 1))
  fi

  if command -v jq >/dev/null; then
    echo "jq: ok"
  else
    echo "jq: missing"
    failures=$((failures + 1))
  fi

  if command -v tmux >/dev/null; then
    echo "tmux: ok"
  else
    echo "tmux: missing (only 'animate' needs it)"
  fi

  if mkdir -p "$EVIDENCE_ROOT" "$SCRATCH_ROOT"; then
    echo "evidence dir: ok ($EVIDENCE_ROOT)"
  else
    echo "evidence dir: NOT WRITABLE"
    failures=$((failures + 1))
  fi

  [[ $failures -eq 0 ]]
}

run() {
  local name="$1"
  shift
  [[ "${1:-}" == "--" ]] && shift
  new_evidence "$name"
  echo "args: $*" >>"$EVIDENCE_DIR/meta.txt"

  local code=0
  set +e
  (cd "$SCRATCH_DIR" && HOME="$SCRATCH_DIR/home" XDG_CONFIG_HOME="$SCRATCH_DIR/config" \
    "$BINARY" "$@" >"$EVIDENCE_DIR/stdout.txt" 2>"$EVIDENCE_DIR/stderr.txt")
  code=$?
  set -e

  echo "exit: $code" >>"$EVIDENCE_DIR/meta.txt"
  echo "$EVIDENCE_DIR"
  return "$code"
}

run_stdin() {
  local name="$1"
  local stdin_file="$2"
  shift 2
  [[ "${1:-}" == "--" ]] && shift
  new_evidence "$name"
  echo "args: $*" >>"$EVIDENCE_DIR/meta.txt"
  echo "stdin: $stdin_file" >>"$EVIDENCE_DIR/meta.txt"
  cp "$stdin_file" "$EVIDENCE_DIR/stdin.txt"

  local code=0
  set +e
  (cd "$SCRATCH_DIR" && HOME="$SCRATCH_DIR/home" XDG_CONFIG_HOME="$SCRATCH_DIR/config" \
    "$BINARY" "$@" <"$stdin_file" >"$EVIDENCE_DIR/stdout.txt" 2>"$EVIDENCE_DIR/stderr.txt")
  code=$?
  set -e

  echo "exit: $code" >>"$EVIDENCE_DIR/meta.txt"
  echo "$EVIDENCE_DIR"
  return "$code"
}

animate() {
  local name="$1"
  shift
  [[ "${1:-}" == "--" ]] && shift
  new_evidence "$name"

  local session="verify-infors-$$-$RANDOM"
  local args=""
  local arg
  for arg in "$@"; do
    args+=" $(printf '%q' "$arg")"
  done

  tmux new-session -d -s "$session" -x 100 -y 30 \
    "cd $(printf '%q' "$SCRATCH_DIR") && HOME=$(printf '%q' "$SCRATCH_DIR/home") XDG_CONFIG_HOME=$(printf '%q' "$SCRATCH_DIR/config") $(printf '%q' "$BINARY") --donut $args"
  sleep 2
  tmux capture-pane -ep -t "$session" >"$EVIDENCE_DIR/stdout.txt" || true
  tmux kill-session -t "$session" 2>/dev/null || true

  echo "exit: captured after 2s" >>"$EVIDENCE_DIR/meta.txt"
  echo "$EVIDENCE_DIR"
}

evidence() {
  find "$EVIDENCE_ROOT" -maxdepth 1 -mindepth 1 -type d 2>/dev/null | sort
}

cleanup() {
  rm -rf "$SCRATCH_ROOT"
  echo "scratch removed; evidence kept under $EVIDENCE_ROOT"
}

cmd="${1:-}"
shift || true
case "$cmd" in
  build) build ;;
  doctor) doctor ;;
  run) run "$@" ;;
  run-stdin) run_stdin "$@" ;;
  animate) animate "$@" ;;
  evidence) evidence ;;
  cleanup) cleanup ;;
  *) usage; exit 2 ;;
esac
