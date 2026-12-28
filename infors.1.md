---
title: infors
section: 1
header: Manual
footer: infors 2.1.0
---

# infors — User Commands

## NAME
infors — a modern, minimal, and the fastest system info tool, written in Rust.

## SYNOPSIS
```
infors [OPTIONS]
infors config <SUBCOMMAND> [OPTIONS]
infors cache <SUBCOMMAND> [OPTIONS]
```

## DESCRIPTION
**infors** is a modern, fast, and highly configurable system information tool written in Rust. It displays system information alongside a distribution logo or custom ASCII art, similar to Neofetch, and is designed for both terminal enthusiasts and new users.

Configuration lives in a single JSON-with-comments file (`config.jsonc`), with inline explanations for every option.

infors can also accept **piped input** to render as ASCII art. This allows users to display custom text logos via standard input.


## SUPPORTED PLATFORMS
- **Linux** — full module set, including distro detection, window manager and desktop environment, theme, resolution, battery and package managers. Tested in CI on `ubuntu-latest`.
- **Windows** — full module set from the registry and DXGI. Tested in CI on `windows-latest`. No Windows binary is released; install the Linux build inside WSL or build from source.
- **macOS 11+** — full module set: distro and codename, model identifier, CPU, memory, disks, GPUs, `pmset` battery, Homebrew and MacPorts. Tested in CI on `macos-latest`.
- **FreeBSD** — full module set: OS and kernel, SMBIOS model, CPU, memory, disks, `pciconf` GPUs, ACPI battery and `pkg`. Native backend in the tree; not built or tested in CI (GitHub hosts no FreeBSD runner).
- **WSL** — runs as the Linux build; the `wsl` extra module reports the Windows build behind it.

Collectors return nothing rather than failing when a value is unavailable, so a module that does not exist on a platform shows `Unknown` or stays blank. External commands in the macOS and FreeBSD backends are always bounded by a timeout. macOS and FreeBSD do not report CPU temperature without root, and Apple Silicon does not expose a CPU clock.

## OPTIONS
- `-v`, `--version`  
  Print version information and exit.
- `-h`, `--help`  
  Show usage information and exit.
- `-l`, `--list-options`  
  List all configuration keys and accepted values. With `--json`, print the reference as `{"sections": [...]}` with each option's `key`, `values` and `description`.
- `-i`, `--init`  
  Create the default configuration file if it does not exist.
- `-r`, `--reinit`  
  Delete the configuration file and regenerate it with bundled defaults.
- `--config <PATH>`  
  Load configuration from a custom JSONC file.
- `--no-config`  
  Ignore files and run with built-in defaults.
- `--json`  
  Print collected system information as JSON and exit. Also accepted by `config`, `cache`, `--list-themes`, `--list-modules` and `--list-options` to print their result as JSON.
- `--format <FORMAT>`  
  Render the collected layout as `text` (default), `json`, `markdown`, `html` or `yaml`. `--json` is shorthand for `--format json`.
- `--timing`  
  Print per-module wall time and whether the value came from the cache to standard error; standard output stays clean.
- `--no-cache`  
  Disable the on-disk cache for this run.
- `--refresh`  
  Ignore cached values, collect everything live, and rewrite the cache.
- `--cache-dir <PATH>`  
  Use a custom cache directory instead of the platform default.
- `--no-color`, `--plain`  
  Disable ANSI colors (also honors the `NO_COLOR` environment variable).
- `--modules <LIST>`  
  Build the layout from the listed modules (comma-separated). The literal `break` inserts a blank spacer line, as it does in the config `modules` array.
- `--list-modules`  
  List every module name accepted in the layout. With `--json`, print `{"modules": [...]}` instead.
- `--completions <SHELL>`  
  Print a completion script for `bash`, `zsh`, `fish`, `powershell`, `nushell`, or `elvish`.
- `--disk-path <LIST>`  
  Limit the disk module to specific mount points.
- `--layout <MODE>`  
  Pick the layout: `side-by-side` (logo beside info), `stacked` (logo above info) or `columns` (info in columns).
- `--columns <N>`  
  Number of columns for `--layout columns` (`0` picks a count from the terminal width).
- `--ascii_distro <DISTRO>`  
  Override the ASCII art distribution for this run (e.g., `arch`, `ubuntu`, `debian`).
- `--ascii_colors <COLORS>`  
  Override the ASCII palette (comma-separated indices such as `1,2,3,4,5,6,7` or `distro`).
- `--custom_ascii_path <PATH>`  
  Use a custom ASCII art file for this run.
- `--logo-image <PATH>`  
  Render a PNG or PPM image as the logo through the kitty graphics or sixel protocol.
- `--logo-protocol <MODE>`  
  Choose the image logo protocol: `auto`, `kitty`, `sixel` or `ascii`.
- `--theme <NAME>`  
  Use a color theme for this run: a bundled one (for example `nord` or `catppuccin-mocha`), `auto` from the terminal palette, or one from the themes directory.
- `--list-themes`  
  List every theme with a preview swatch line and its source (`auto`, `bundled` or `user`), then exit. With `--json`, print `{"themes": [...]}` with each theme's `name`, `source`, `description` and `palette`.
- `--no-theme`  
  Ignore config and CLI themes and use the built-in default palette.
- `--color-blocks <GLYPH>`  
  Change the glyph used for the color swatch (default: `●`).
- `--battery-display <MODE>`  
  Switch battery output between `off`, `bar`, `infobar`, and `barinfo`.
- `--disk-display <MODE>`  
  Select disk output (`info`, `percentage`, `infobar`, `barinfo`, `bar`).
- `--disk-subtitle <MODE>`  
  Choose disk labels (`name`, `dir`, `none`, `mount`).
- `--memory-unit <UNIT>`  
  Force memory units (`kib`, `mib`, `gib`).
- `--packages <MODE>`  
  Control package summaries (`off`, `on`, `tiny`).
- `--public-ip` / `--no-public-ip`  
  Allow or forbid the `public_ip` module to make an outbound HTTPS request (default: off).
- `--uptime <MODE>` / `--os-age <MODE>`  
  Pick shorthand (`full`, `tiny`, `seconds`).
- `--distro-display <MODE>`  
  Set OS detail level (e.g., `name`, `name_version`, `name_model_arch`).
- `--cpu-temp-unit <UNIT>`  
  Select CPU temperature units (`C`, `F`, or `off` to hide).
- `--only <LIST>`  
  Render only the listed modules (comma-separated).
- `--hide <LIST>`  
  Hide specific modules (comma-separated).
- `--only <LIST>` / `--modules <LIST>`  
  Filter the configured layout or compose a new one from module names.
- `--donut`  
  Spin the ASCII logo as a 3D donut in the terminal. Press Ctrl+C to exit; one frame is printed when output is piped.
- Boolean toggles follow a paired pattern—use `--cpu-speed` / `--no-cpu-speed`, `--shell-path` / `--no-shell-path`, `--memory-percent` / `--no-memory-percent`, `--refresh-rate` / `--no-refresh-rate`, etc.


## SUBCOMMANDS
- `config path [--shell]`  
  Print the active config path. With `--shell`, print an `export XDG_CONFIG_HOME=...` line instead (single-quoted, so `$`, backticks, and spaces in the path stay literal).
- `config init [--force]`  
  Write the bundled default config when the file is missing. `--force` overwrites an existing file with the defaults.
- `config check`  
  Parse the active config (or the `--config` path). On failure it reports `file:line:column`, the offending key, and a hint. Exits `0` when the file parses and a run would start, `1` when it does not parse or when the config carries a problem a run would abort on (an image logo with no `logo.source`, or an unknown `logo.protocol`). A `flags.columns` above 8 is a warning.
- `config edit`  
  Open the config in `$VISUAL`, falling back to `$EDITOR`. Prints a clear error when neither is set.
- `config show`  
  Print the effective configuration — bundled defaults, then the file, then any flags given on the command line — as JSONC.
- `config schema`  
  Print the bundled JSON Schema so editors can reference it without the file on disk.

Every `config` action accepts `--json` (or `--format json`): `show` prints the effective config as plain JSON with no comment line, `path` prints `{"path": ...}` (plus `"shell"` with `--shell`), `check` prints `{"ok": true, "flags": N, "modules": N, "problems": [], "warnings": [...]}`, a `problems` array with `ok: false` for a config a run would abort on, or a parse failure object with `error` and `hint` (plus `line`, `column` and `key` when the file parsed far enough), and `init`/`edit` report `ok` and `path`. The default text output is unchanged.

Unknown keys and unknown module names are reported on stderr as warnings with a "did you mean" suggestion. They never abort a run, so existing configs keep working.

- `cache stats`  
  Report, per collector, the number of entries, their bytes, the oldest and newest age, the configured TTL, and the state — `live`, `expired`, `corrupt`, `stale-schema` or `unknown` — followed by a one-line total and the size cap's eviction counter. Corrupt, truncated and older-schema files are counted as reclaimable, never as live. The output is plain text with no color.
- `cache clear [--all] [--collector <NAME>]... [--yes]`  
  Delete the named collectors' entries, or every entry with `--all`. With neither flag it prints what it would remove and removes nothing; `--yes` on its own clears everything. A missing cache directory is reported as empty, not as an error.
- `cache prune`  
  Delete entries that are expired, corrupt, older-schema, or belong to a collector that is no longer cached, and report the bytes reclaimed. Safe to run while `infors` is running.

Every `cache` action accepts `--json` (or `--format json`): `stats` reports `dir`, `exists`, `enabled`, `max_bytes`, `evictions`, totals and a `collectors` array whose rows carry `collector`, `entries`, `bytes`, `oldest_age`, `newest_age`, `ttl` and `state`; `clear` and `prune` report `removed`, `removed_bytes`, `failed` and what was kept or would be removed. Exit codes are unchanged.

Nothing outside the resolved cache directory is ever modified, and a failed delete is reported on stderr and makes the command exit `1`.

## CONFIGURATION
infors uses a single JSONC file for configuration, typically located at:
```
$XDG_CONFIG_HOME/infors/
~/.config/infors/
```

The configuration file is:
- **config.jsonc**: Includes `flags`, an ordered `modules` (`layout`) array, and an optional `logo` override (`type` `auto`/`file`/`image`, `source`, `protocol` for image logos, and `padding`). Use strings like `"break"` for spacers or objects with `type`/`key` to control the output. JSONC keeps comments intact so every option is documented in place.

Edit the file to adjust appearance, enabled modules, spacing, or output order.

## THEMES
infors ships nine bundled palettes plus `auto` from the terminal palette, and loads more from a themes directory:
- Linux / BSD: `$XDG_CONFIG_HOME/infors/themes` (usually `~/.config/infors/themes`)
- Windows: `%APPDATA%\infors\themes`

Each `*.jsonc` file there holds one palette with the same fields as the bundled themes — `title`, `label`, `value`, `accent`, `key`, `separator`, `error`, `warn`, and an `ascii` array of eight ANSI colors. The file name without `.jsonc` is the theme name unless the file sets `name`. `assets/example-theme.jsonc` is a commented example.

`--theme auto` (or `"theme": "auto"`) derives a truecolor theme from the terminal palette using OSC 10/11/4 queries, falling back to `COLORFGBG` and then to `default` with a warning. `INFORS_TERMINAL_PALETTE` can supply a palette directly (`fg=#eeeeee;bg=#101010;4=#3366cc`).

Precedence, highest first: `--no-theme`, `--theme <NAME>`, the config `theme` key, then `default`. A user file shadows a bundled theme with the same name. `--list-themes` marks every row `auto`, `bundled` or `user`. An omitted color falls back to the default palette with one warning on stderr, and a file that is not UTF-8, is not valid JSONC, or has a wrongly typed field is reported with its file name, field and expected type, then skipped in favor of `default`; the run never aborts because of a theme file.

## SHELL COMPLETIONS
`infors --completions <SHELL>` writes a completion script for `bash`, `zsh`, `fish`, `powershell`, `nushell` and `elvish`. Every script knows the full flag set, both halves of each boolean toggle and the six `config` actions, and offers the module names for `--modules`, `--only` and `--hide`, the theme names for `--theme` and the six supported shells for `--completions` as values. The flag list is generated from the same table as `infors --help`.

- `bash`: `infors --completions bash > ~/.local/share/bash-completion/completions/infors`
- `zsh`: `infors --completions zsh > "${fpath[1]}/_infors"`
- `fish`: `infors --completions fish > ~/.config/fish/completions/infors.fish`
- `powershell`: add `infors --completions powershell | Out-String | Invoke-Expression` to `$PROFILE`
- `nushell`: `infors --completions nushell | save -f ~/.config/nushell/completions/infors.nu`, then `source` that file from `config.nu`
- `elvish`: `infors --completions elvish >> ~/.config/elvish/rc.elv`

## INSTALLATION
Besides the release packages and `cargo install`, the repository carries a Nix flake, a Dockerfile, a `PKGBUILD` for Arch Linux, a Homebrew formula at `Formula/infors.rb`, a winget manifest template under `packaging/winget/`, and the recipe for a fully static `x86_64-unknown-linux-musl` binary. The AUR, Homebrew and winget packages are not published yet; `packaging/README.md` records the publishing checklist. The commands are maintained in one place, the README's "Other ways to install" section: <https://github.com/Unanimous-Inc/infors#other-ways-to-install>.

Note that the Linux build links `libX11` and `libXrandr`; both must be present to link, and at runtime for the resolution module.

## EXAMPLES
- `infors`  
  Display system information using the current configuration.
- `infors --ascii_distro debian`  
  Show system info with Debian ASCII art, regardless of detected distro.
- `infors --init`  
  Create the default config file if missing.
- `infors --reinit`  
  Delete and regenerate the config file.
- `echo "Rustacean" | infors`  
  Display system info with a piped ASCII logo generated from the input text.
- `infors --donut`  
  Spin the configured ASCII logo as a 3D donut animation.  
- `infors config path`  
  Print where the active config lives.
- `infors config check`  
  Validate the config and report the line, column, and key of any problem.
- `infors config show --memory-unit gib --only cpu,memory`  
  Show the effective configuration with those flags applied.
- `infors config show --json`  
  Print the effective configuration as plain JSON for scripts.
- `infors cache stats --json`  
  Print the cache report as JSON.
- `infors --list-themes --json`  
  Print every theme with its source and palette as JSON.
- `infors --list-options --json`  
  Print the configuration reference as JSON.
- `infors --theme nord-ish`  
  Use a user theme whose palette lives in `$XDG_CONFIG_HOME/infors/themes/nord-ish.jsonc`.
- `fortune | cowsay | infors`  
  fortune generates a random quote.
  cowsay wraps it in a cow speech bubble (ASCII art).
  infors takes piped input and displays it as an ASCII logo.


## ENVIRONMENT
- **XDG_CONFIG_HOME**: Specifies the base directory for user-specific configuration files. Defaults to `~/.config` if not set.
- **VISUAL**, **EDITOR**: Editor used by `infors config edit`; `VISUAL` takes precedence.
- **INFORS_THEMES_DIR**: Directory scanned for user `*.jsonc` theme files. Defaults to `<config>/infors/themes` (`%APPDATA%\infors\themes` on Windows).
- **INFORS_TERMINAL_PALETTE**: Palette used by `--theme auto` instead of querying the terminal (`fg=#rrggbb;bg=#rrggbb;0=#rrggbb;...`).
- **COLORFGBG**: Fallback foreground/background indices for `--theme auto` when the terminal does not answer OSC queries.
- **XDG_CACHE_HOME**: Base directory for the on-disk collector cache. Defaults to `~/.cache` if not set; the cache lives in its `infors` subdirectory. On Windows it is `%LOCALAPPDATA%\infors\cache`.

## FILE
- `~/.config/infors/config.jsonc`
- `~/.config/infors/themes/*.jsonc` (user themes)
- `~/.cache/infors/` (cache; `infors cache clear --all` empties it, or honor `cache.dir` / `--cache-dir`)

## WIKI
Please report bugs or feature requests at:  
https://github.com/Unanimous-Inc/infors/wiki

## BUGS
Please report bugs or feature requests at:  
https://github.com/Unanimous-Inc/infors/issues

## AUTHOR
Written by ArtificialXDev <snape@ArtificialXDev.com>
