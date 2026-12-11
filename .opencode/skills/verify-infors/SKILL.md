---
name: verify-infors
description: Drive the infors CLI like a user and capture proof for a change. Use when verifying infors output, JSON mode, module/layout composition, config handling, piped ASCII logos, or the --donut animation in this repository.
---

# Verify infors

`infors` is a Rust CLI: a Neofetch-style system information tool. The user-facing surface is the
command line (one-shot fetch output, JSON mode, layout/config composition) plus the interactive
`--donut` animation. There is no server and no browser UI.

Run every command from the repository root: `/home/arti/.t3/projects/infors`.

## Launch

Short-lived CLI: "launch" means build the binary once, then start each drive in its own isolated
environment.

```bash
.opencode/skills/verify-infors/scripts/verify.sh build
```

The helper compiles `target/debug/infors`. It is ready when:

```bash
target/debug/infors --version
```

prints `infors <version>`. Each `verify.sh run` starts a fresh process with its own
`HOME`/`XDG_CONFIG_HOME` under `target/verify-infors/scratch/`, so the user's real config is never
read or written. There is no long-running process to tear down; `verify.sh cleanup` removes scratch
state.

**Toolchain gotcha:** this machine manages Rust with `mise`. A `cargo` shim may exist on `PATH`
while no toolchain is activated, so `command -v cargo` succeeding is not enough.
`verify.sh` probes `cargo --version` and falls back to `mise exec rust@stable -- cargo`.

## Doctor

Read-only health check; run it first whenever something looks off:

```bash
.opencode/skills/verify-infors/scripts/verify.sh doctor
```

It checks the binary exists and reports its version, `jq`, `tmux` (only needed by `animate`), and
that the evidence directory is writable. Exit code `0` means the instance is worth driving.

## Drive

The harness is the CLI itself, driven through the helper:

```bash
# One-shot run: <name> is used in the evidence path; everything after is passed to infors.
.opencode/skills/verify-infors/scripts/verify.sh run default-fetch -- --no-config --no-color

# Piped ASCII logo (stdin from a file).
.opencode/skills/verify-infors/scripts/verify.sh run-stdin piped-logo /tmp/opencode/logo.txt --no-config

# Interactive animation: runs inside a tmux PTY for 2 seconds, captures the frame, kills the session.
.opencode/skills/verify-infors/scripts/verify.sh animate donut --no-config --ascii_distro arch
```

Prefer stable, machine-checkable handles over eyeballing:

- `--json` plus `jq` for values (`jq -e '.kernel' "$DIR/stdout.txt"`).
- Exit codes (`meta.txt` records them) for CLI error paths.
- `--list-modules`, `--help`, `--completions` for the documented surface.
- Grep on plain (`--no-color`) output for labels.

## Evidence

Every drive writes `target/verify-infors/evidence/<timestamp>-<name>/`:

- `meta.txt` — command, args, commit, date, exit code, and stdin file when used.
- `stdout.txt` / `stderr.txt` — captured output (ANSI sequences included for the donut).
- `stdin.txt` — the piped logo, for `run-stdin`.

Proof standards:

- Exercise the real path a user would: run `infors` itself, not a unit test or internal setter.
- Capture the action and the resulting state (command + exit code + output), not just the final screen.
- Verify side effects: files created under the isolated config dir, JSON fields, exit codes.
- The only mock is the isolated `HOME`/`XDG_CONFIG_HOME`; nothing else is faked.
- For the animation, a tmux capture of the live PTY is the proof; a single non-TTY frame only proves
  the renderer, not the loop.

## Cleanup

```bash
.opencode/skills/verify-infors/scripts/verify.sh cleanup
```

Removes scratch directories and any tmux sessions the helper started (it kills the session it
created, never processes by name). Evidence is never deleted: confirm with
`verify.sh evidence` after cleanup.

## Helpers

- `scripts/verify.sh` (executable) — `build`, `doctor`, `run`, `run-stdin`, `animate`, `evidence`,
  `cleanup`. Run `scripts/verify.sh` with no arguments for usage.

## Gotchas

- Non-TTY stdout still prints the full fetch output with the sequential renderer; colors are only
  governed by `--no-color`/`NO_COLOR`, not by TTY detection.
- When stdin is not a terminal, infors treats it as the ASCII logo. Use `run-stdin` deliberately;
  otherwise agent shells usually provide an empty stdin.
- `--donut` loops forever on a TTY. Never run it without the tmux/timeout wrapper from `animate`.
- `--only` filters the existing layout and cannot add modules; use `--modules` to compose.
