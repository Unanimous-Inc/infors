# JSON output

## Sub-features

- `--json` prints the collected values as pretty JSON and exits.
- Every layout module appears as a field; small pluggable modules land under `"extras"`.
- Composes with `--modules`/`--only`/`--hide` to choose which collectors run.

## How to get to it (user POV)

`infors --json` (or with any layout/config flags). Output is meant for scripts and status bars.

## Driving it with verify.sh

```bash
DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run json-output -- --json --no-config --modules distro,kernel,terminal)
cat "$DIR/meta.txt"                     # exit: 0
jq -e '.distro and .kernel' "$DIR/stdout.txt"
jq -e '.extras.terminal' "$DIR/stdout.txt"
jq -e '.extras | has("swap") | not' "$DIR/stdout.txt"   # not collected, not invented
```

## Gotchas

- Fields that were not collected serialize as `null`; assert presence, not non-null, for
  hardware-dependent values.
- `--only` filters the configured layout (it cannot add a module). Use `--modules` to compose a
  layout from scratch.
- Extra modules only appear in `"extras"` when their entry is in the layout.
- JSON is emitted even when stdout is not a TTY, so this is the most reliable assertion surface.
