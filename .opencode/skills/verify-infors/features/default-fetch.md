# Default fetch output

## Sub-features

- Prints the distro ASCII logo next to the information column.
- Information rows come from the configured layout: titles, distro, kernel, packages, shell, WM,
  DE, theme, colors, model, CPU, GPU, disk, resolution, memory, OS age, uptime.
- Piped stdin replaces the ASCII logo (`echo "Rustacean" | infors`).

## How to get to it (user POV)

Run `infors` in a terminal. With no config it creates `~/.config/infors/config.jsonc` and renders the
default layout. `infors --no-config` uses built-in defaults; `infors --help` documents the flags.

## Driving it with verify.sh

```bash
DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run default-fetch -- --no-config --no-color)
cat "$DIR/meta.txt"          # exit: 0
grep -q "Distro" "$DIR/stdout.txt" || true   # labels are configurable; check a stable one
grep -qE "Kernel|Uptime" "$DIR/stdout.txt"
```

Piped logo:

```bash
printf 'Rustacean\n' > /tmp/opencode/logo.txt
DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run-stdin piped-logo /tmp/opencode/logo.txt --no-config --no-color)
grep -q "Rustacean" "$DIR/stdout.txt"
```

## Gotchas

- Default labels are user-configurable (`key` in the layout), so assert on values or on labels from
  the shipped default config, not on arbitrary user config.
- Some rows depend on the hardware (GPU, battery, song) and may be absent or `Unknown`.
- Colors come from the palette; pass `--no-color` for grep-friendly output.
- The first no-config run creates the isolated config under the scratch `XDG_CONFIG_HOME`; that is
  expected, not a side effect on the real machine.
