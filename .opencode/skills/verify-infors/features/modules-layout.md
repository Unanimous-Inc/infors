# Module & layout composition

## Sub-features

- `--modules a,b,c` builds the layout from scratch.
- `--only a,b` keeps only listed modules of the current layout; `--hide a,b` removes listed ones.
- `--list-modules` prints every accepted module name (built-ins + extras).
- Extra modules: `swap`, `icons`, `cursor`, `wm_theme`, `local_ip`, `terminal`, `locale`,
  `timezone`, `board`, `bios`, `boot_mode`, `virtualization`, `gpu_driver`, `battery_time`,
  `dark_mode`, `load`, `users`, `init`, `display_server`, `font`.

## How to get to it (user POV)

Pass the flags to `infors`, or put the same names in the `modules` array of `config.jsonc`.

## Driving it with verify.sh

```bash
DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run list-modules -- --list-modules)
grep -qx "swap" "$DIR/stdout.txt"
grep -qx "local_ip" "$DIR/stdout.txt"

DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run composed-layout -- --no-config --no-color --modules distro,swap,local_ip)
grep -q "Swap" "$DIR/stdout.txt"
grep -q "Local IP" "$DIR/stdout.txt"
! grep -q "Kernel" "$DIR/stdout.txt"   # not in the composed layout

DIR=$(.opencode/skills/verify-infors/scripts/verify.sh run hidden-layout -- --no-config --no-color --hide kernel,disk)
! grep -q "Kernel" "$DIR/stdout.txt"
```

## Gotchas

- Module names are normalized: lowercase, `-` becomes `_`.
- An unknown module name is not an error: the renderer emits a fallback line
  `<Label> <name>`. Assert on the known-good names instead.
- `--only` cannot add a module that is absent from the config; `--modules` is the way to introduce
  one.
- Extra modules that cannot be collected on this platform render `Unknown`; check the platform
  before asserting a value.
- `--disk-path /,/home` limits the disk module to the given mount points.
