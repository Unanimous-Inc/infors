# 3D donut animation

## Sub-features

- `--donut` spins the resolved ASCII logo as a textured 3D torus, colored with the distro palette,
  until interrupted (Ctrl+C).
- Piped ASCII input becomes the donut texture (`fortune | cowsay | infors --donut`).
- When stdout is not a TTY, a single frame is printed and the process exits.
- `--no-color` / `NO_COLOR` render the frame without ANSI colors.

## How to get to it (user POV)

`infors --donut` in a terminal; combine with `--ascii_distro`, `--ascii_colors`,
`--custom_ascii_path`, or piped input.

## Driving it with verify.sh

Animation (the real path, 2 seconds of live PTY):

```bash
DIR=$(.opencode/skills/verify-infors/scripts/verify.sh animate donut --no-config --ascii_distro arch)
test -s "$DIR/stdout.txt"
grep -q $'\x1b\[' "$DIR/stdout.txt"      # ANSI-colored frame captured from the PTY
```

Deterministic single frame (non-TTY):

```bash
DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run donut-frame -- --donut --no-config --no-color --ascii_distro arch)
awk 'length > max { max = length } END { print max }' "$DIR/stdout.txt"   # bounded width
! grep -qE "Disk|Kernel|Omarchy" "$DIR/stdout.txt"                      # no info column in donut mode
```

## Gotchas

- The TTY loop never ends by itself; `animate` captures the tmux pane after 2 seconds and kills the
  session it created. Never run the bare command without that wrapper.
- `capture-pane -e` keeps escape sequences, so the evidence is colored text; compare structure, not
  exact frames (angles advance every 33 ms).
- The donut is an easter egg: it replaces the info column entirely.
- Terminal size in tmux is fixed at 100x30 by the helper; the renderer clamps to the viewport.
