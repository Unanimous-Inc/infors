use crate::config;
use std::collections::{HashMap, HashSet};

/// Captures configuration overrides controlled by CLI switches.
#[derive(Default, Debug, Clone)]
pub struct CliOverrides {
    pub flags: HashMap<String, String>,
    pub only_modules: Option<Vec<String>>,
    pub hide_modules: HashSet<String>,
    pub config_path: Option<String>,
    pub use_defaults: bool,
    pub donut: bool,
    pub no_color: bool,
    pub theme: Option<String>,
    pub no_theme: bool,
    pub json: bool,
    pub modules: Option<Vec<String>>,
    pub no_cache: bool,
    pub refresh: bool,
    pub cache_dir: Option<String>,
    pub timing: bool,
    pub format: Option<String>,
    pub logo_image: Option<String>,
    pub logo_protocol: Option<String>,
}

impl CliOverrides {
    fn set_bool(&mut self, key: &str, value: bool) {
        self.flags.insert(
            key.to_string(),
            if value { "true" } else { "false" }.to_string(),
        );
    }

    fn set_string(&mut self, key: &str, value: String) {
        self.flags.insert(key.to_string(), value);
    }
}

/// Parses command-line arguments and returns CLI overrides.
///
/// Exits early with `Err(code)` when a flag performs an action such as
/// `--help` (code `0`) or reports a usage error (code `1`).
pub fn handle_args<I: Iterator<Item = String>>(args: I) -> Result<CliOverrides, i32> {
    let args: Vec<String> = args.collect();
    let json_requested = args_request_json(&args);
    let mut overrides = CliOverrides::default();
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" | "-v" | "-V" => {
                println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
                return Err(0);
            }
            "--help" | "-h" => {
                print_help();
                return Err(0);
            }
            "--list-options" | "-l" => {
                if json_requested {
                    print!("{}", render_options_json());
                } else {
                    list_options();
                }
                return Err(0);
            }
            "--list-modules" => {
                if json_requested {
                    print!(
                        "{}",
                        crate::formats::render_json(&serde_json::json!({
                            "modules": crate::core::module_names(),
                        }))
                    );
                } else {
                    for name in crate::core::module_names() {
                        println!("{name}");
                    }
                }
                return Err(0);
            }
            "--completions" => {
                let shell = expect_value(&mut args, "--completions")?;
                let rendered = completions(&shell);
                print!("{rendered}");
                if !rendered.ends_with('\n') {
                    println!();
                }
                return Err(if crate::cli::completions::is_supported(&shell) {
                    0
                } else {
                    1
                });
            }
            "--init" | "-i" => {
                let results = config::ensure_config_files_exist();
                for (file, created) in results {
                    if created {
                        println!("✅ Created missing config: {file}");
                    } else {
                        println!("✔️ Config already exists: {file}");
                    }
                }
                return Err(0);
            }
            "--reinit" | "-r" => {
                let result = config::delete_config_files();
                for (file, ok) in result {
                    println!(
                        "{} {}\n use --help for more info",
                        if ok {
                            "🗑️ Deleted"
                        } else {
                            "⚠️ Failed to delete"
                        },
                        file
                    );
                }

                let result = config::generate_config_files();
                for (file, ok) in result {
                    println!(
                        "{} {}\n use --help for more info",
                        if ok {
                            "✅ Generated"
                        } else {
                            "⚠️ Failed to generate"
                        },
                        file
                    );
                }
                return Err(0);
            }
            "--config" => {
                let val = expect_value(&mut args, "--config")?;
                overrides.use_defaults = false;
                overrides.config_path = Some(val);
            }
            "config" => {
                let rest: Vec<String> = args.collect();
                let (sub_args, flag_args) = split_config_args(&rest);

                let extra = handle_args(flag_args.into_iter())?;
                merge_overrides(&mut overrides, extra);

                return match config::cli::parse(
                    &sub_args,
                    overrides.config_path.as_deref(),
                    overrides.use_defaults,
                ) {
                    Ok(Some(command)) => {
                        let code = config::cli::run(&command, &overrides);
                        Err(code)
                    }
                    Ok(None) => {
                        println!("{}", config::cli::help());
                        Err(0)
                    }
                    Err(message) => {
                        println!("❌ {message}");
                        println!("⚠️ use `infors config --help` for more info");
                        Err(1)
                    }
                };
            }
            "cache" => {
                let rest: Vec<String> = args.collect();
                let (sub_args, flag_args) = split_cache_args(&rest);

                let extra = handle_args(flag_args.into_iter())?;
                merge_overrides(&mut overrides, extra);

                return match crate::cache::cli::parse(&sub_args) {
                    Ok(Some(command)) => {
                        let code = crate::cache::cli::run(&command, &overrides);
                        Err(code)
                    }
                    Ok(None) => {
                        print!("{}", crate::cache::cli::help());
                        Err(0)
                    }
                    Err(message) => {
                        println!("❌ {message}");
                        println!("⚠️ use `infors cache --help` for more info");
                        Err(1)
                    }
                };
            }
            "--no-config" => {
                overrides.use_defaults = true;
                overrides.config_path = None;
            }
            "--donut" => {
                overrides.donut = true;
            }
            "--json" => {
                overrides.json = true;
            }
            "--format" => {
                let val = expect_value(&mut args, "--format")?;
                let normalized = val.trim().to_ascii_lowercase();
                match normalized.as_str() {
                    "text" | "json" | "markdown" | "md" | "html" | "yaml" | "yml" => {
                        overrides.format = Some(normalized);
                    }
                    _ => {
                        println!(
                            "❌ Invalid value for --format: {val} (expected text, json, markdown, html or yaml)"
                        );
                        println!("⚠️ use --help for more info");
                        return Err(1);
                    }
                }
            }
            "--timing" => {
                overrides.timing = true;
            }
            "--no-cache" => {
                overrides.no_cache = true;
            }
            "--refresh" => {
                overrides.refresh = true;
            }
            "--cache-dir" => {
                let val = expect_value(&mut args, "--cache-dir")?;
                overrides.cache_dir = Some(val);
            }
            "--no-color" | "--plain" => {
                overrides.no_color = true;
            }
            "--theme" => {
                let val = expect_value(&mut args, "--theme")?;
                overrides.theme = Some(val);
            }
            "--no-theme" => {
                overrides.no_theme = true;
            }
            "--list-themes" => {
                let no_color = overrides.no_color
                    || std::env::var_os("NO_COLOR").is_some()
                    || std::env::args().any(|arg| arg == "--no-color" || arg == "--plain");
                let user_themes = crate::modules::theme::load_user_themes();
                for warning in user_themes.warnings() {
                    eprintln!("⚠️ {warning}");
                }
                if json_requested {
                    print!("{}", crate::modules::theme::list_themes_json(&user_themes));
                } else {
                    print!(
                        "{}",
                        crate::modules::theme::list_themes(!no_color, &user_themes)
                    );
                }
                return Err(0);
            }
            "--modules" => {
                let val = expect_value(&mut args, "--modules")?;
                let modules = parse_module_list("--modules", &val)?;
                overrides.modules = if modules.is_empty() {
                    None
                } else {
                    Some(modules)
                };
            }
            "--ascii_distro" => {
                let val = expect_value(&mut args, "--ascii_distro")?;
                overrides.set_string("ascii_distro", val);
            }
            "--ascii_colors" => {
                let val = expect_value(&mut args, "--ascii_colors")?;
                overrides.set_string("ascii_colors", val);
            }
            "--custom_ascii_path" => {
                let val = expect_value(&mut args, "--custom_ascii_path")?;
                overrides.set_string("custom_ascii_path", val);
            }
            "--logo-image" => {
                let val = expect_value(&mut args, "--logo-image")?;
                overrides.logo_image = Some(val);
            }
            "--logo-protocol" => {
                let val = expect_value(&mut args, "--logo-protocol")?;
                overrides.logo_protocol = Some(val);
            }
            "--battery-display" => {
                let val = expect_value(&mut args, "--battery-display")?;
                overrides.set_string("battery_display", val);
            }
            "--disk-display" => {
                let val = expect_value(&mut args, "--disk-display")?;
                overrides.set_string("disk_display", val);
            }
            "--disk-subtitle" => {
                let val = expect_value(&mut args, "--disk-subtitle")?;
                overrides.set_string("disk_subtitle", val);
            }
            "--disk-path" => {
                let val = expect_value(&mut args, "--disk-path")?;
                overrides.set_string("disk_paths", val);
            }
            "--layout" => {
                let val = expect_value(&mut args, "--layout")?;
                let normalized = val.trim().to_ascii_lowercase().replace('_', "-");
                let canonical = match normalized.as_str() {
                    "side-by-side" | "sidebyside" => "side-by-side",
                    "stacked" | "stack" => "stacked",
                    "columns" | "column" => "columns",
                    _ => {
                        println!(
                            "❌ Invalid value for --layout: {val} (expected side-by-side, stacked or columns)"
                        );
                        println!("⚠️ use --help for more info");
                        return Err(1);
                    }
                };
                overrides.set_string("layout_mode", canonical.to_string());
            }
            "--columns" => {
                let val = expect_value(&mut args, "--columns")?;
                match val.trim().parse::<usize>() {
                    Ok(columns) if columns <= 8 => {
                        overrides.set_string("columns", columns.to_string());
                    }
                    _ => {
                        println!("❌ Invalid value for --columns: {val} (expected 0-8)");
                        println!("⚠️ use --help for more info");
                        return Err(1);
                    }
                }
            }
            "--memory-unit" => {
                let val = expect_value(&mut args, "--memory-unit")?;
                overrides.set_string("memory_unit", val);
            }
            "--packages" | "--package-managers" => {
                let val = expect_value(&mut args, arg.as_str())?;
                overrides.set_string("package_managers", val);
            }
            "--uptime" => {
                let val = expect_value(&mut args, "--uptime")?;
                overrides.set_string("uptime_shorthand", val);
            }
            "--os-age" => {
                let val = expect_value(&mut args, "--os-age")?;
                overrides.set_string("os_age_shorthand", val);
            }
            "--distro-display" => {
                let val = expect_value(&mut args, "--distro-display")?;
                overrides.set_string("distro_display", val);
            }
            "--color-blocks" => {
                let val = expect_value(&mut args, "--color-blocks")?;
                overrides.set_string("color_blocks", val);
            }
            "--cpu-temp-unit" => {
                let val = expect_value(&mut args, "--cpu-temp-unit")?;
                overrides.set_string("cpu_temp", val);
            }
            "--only" => {
                let val = expect_value(&mut args, "--only")?;
                let modules = parse_module_list("--only", &val)?;
                overrides.only_modules = if modules.is_empty() {
                    None
                } else {
                    Some(modules)
                };
            }
            "--hide" => {
                let val = expect_value(&mut args, "--hide")?;
                for entry in parse_module_list("--hide", &val)? {
                    overrides.hide_modules.insert(entry);
                }
            }
            "--memory-percent" => overrides.set_bool("memory_percent", true),
            "--no-memory-percent" => overrides.set_bool("memory_percent", false),
            "--cpu-show-temp" => overrides.set_bool("cpu_show_temp", true),
            "--no-cpu-show-temp" => overrides.set_bool("cpu_show_temp", false),
            "--cpu-speed" => overrides.set_bool("cpu_speed", true),
            "--no-cpu-speed" => overrides.set_bool("cpu_speed", false),
            "--cpu-frequency" => overrides.set_bool("cpu_frequency", true),
            "--no-cpu-frequency" => overrides.set_bool("cpu_frequency", false),
            "--cpu-cores" => overrides.set_bool("cpu_cores", true),
            "--no-cpu-cores" => overrides.set_bool("cpu_cores", false),
            "--cpu-brand" => overrides.set_bool("cpu_brand", true),
            "--no-cpu-brand" => overrides.set_bool("cpu_brand", false),
            "--shell-path" => overrides.set_bool("shell_path", true),
            "--no-shell-path" => overrides.set_bool("shell_path", false),
            "--shell-version" => overrides.set_bool("shell_version", true),
            "--no-shell-version" => overrides.set_bool("shell_version", false),
            "--refresh-rate" => overrides.set_bool("refresh_rate", true),
            "--no-refresh-rate" => overrides.set_bool("refresh_rate", false),
            "--de-version" => overrides.set_bool("de_version", true),
            "--no-de-version" => overrides.set_bool("de_version", false),
            "--public-ip" => overrides.set_bool("public_ip", true),
            "--no-public-ip" => overrides.set_bool("public_ip", false),
            _ => {
                println!("❌ Unknown argument: {}", arg);
                print_help();
                return Err(1);
            }
        }
    }

    Ok(overrides)
}

/// True when the parsed overrides ask for JSON output, either with `--json`
/// or with `--format json`.
pub fn wants_json(overrides: &CliOverrides) -> bool {
    overrides.json || overrides.format.as_deref() == Some("json")
}

/// True when the raw argument list asks for JSON output, regardless of where
/// `--json` or `--format json` sits relative to a list flag such as
/// `--list-modules` or `--list-themes`.
fn args_request_json(args: &[String]) -> bool {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--json" => return true,
            "--format" => {
                if iter
                    .next()
                    .is_some_and(|value| value.eq_ignore_ascii_case("json"))
                {
                    return true;
                }
            }
            flag if VALUE_FLAGS.contains(&flag) => {
                iter.next();
            }
            _ => {}
        }
    }
    false
}

/// Flags that consume the following argument as their value.
const VALUE_FLAGS: &[&str] = &[
    "--completions",
    "--format",
    "--theme",
    "--config",
    "--modules",
    "--only",
    "--hide",
    "--ascii_distro",
    "--ascii_colors",
    "--custom_ascii_path",
    "--logo-image",
    "--logo-protocol",
    "--battery-display",
    "--disk-display",
    "--disk-subtitle",
    "--disk-path",
    "--layout",
    "--columns",
    "--memory-unit",
    "--packages",
    "--package-managers",
    "--uptime",
    "--os-age",
    "--distro-display",
    "--color-blocks",
    "--cpu-temp-unit",
    "--cache-dir",
];

/// Splits the arguments after `config` into the subcommand and global flags.
///
/// This keeps `infors config show --memory-unit gib` and
/// `infors --memory-unit gib config show` equivalent: flags on either side of
/// the `config` keyword reach the same override set.
fn split_config_args(rest: &[String]) -> (Vec<String>, Vec<String>) {
    let mut sub_args = Vec::new();
    let mut flag_args = Vec::new();
    let mut args = rest.iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--shell" | "--force" | "-f" | "--help" | "-h" | "help" => {
                sub_args.push(arg.clone());
            }
            _ if arg.starts_with('-') => {
                flag_args.push(arg.clone());
                if VALUE_FLAGS.contains(&arg.as_str())
                    && let Some(value) = args.next()
                {
                    flag_args.push(value.clone());
                }
            }
            _ => sub_args.push(arg.clone()),
        }
    }

    (sub_args, flag_args)
}

/// Splits the arguments after `cache` into the subcommand and global flags.
///
/// `--collector`, `--all` and `--yes` belong to the subcommand; everything else
/// (`--cache-dir`, `--config`, `--no-config`, …) is parsed exactly like a normal
/// flag, on either side of the `cache` keyword.
fn split_cache_args(rest: &[String]) -> (Vec<String>, Vec<String>) {
    let mut sub_args = Vec::new();
    let mut flag_args = Vec::new();
    let mut args = rest.iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--collector" => {
                sub_args.push(arg.clone());
                if let Some(value) = args.next() {
                    sub_args.push(value.clone());
                }
            }
            "--all" | "--yes" | "-y" | "--help" | "-h" | "help" => sub_args.push(arg.clone()),
            _ if arg.starts_with('-') => {
                flag_args.push(arg.clone());
                if VALUE_FLAGS.contains(&arg.as_str())
                    && let Some(value) = args.next()
                {
                    flag_args.push(value.clone());
                }
            }
            _ => sub_args.push(arg.clone()),
        }
    }

    (sub_args, flag_args)
}

/// Folds flags parsed after the `config` keyword into the main override set.
fn merge_overrides(base: &mut CliOverrides, extra: CliOverrides) {
    base.flags.extend(extra.flags);
    base.hide_modules.extend(extra.hide_modules);
    if extra.only_modules.is_some() {
        base.only_modules = extra.only_modules;
    }
    if extra.config_path.is_some() {
        base.config_path = extra.config_path;
        base.use_defaults = false;
    }
    if extra.use_defaults {
        base.use_defaults = true;
        base.config_path = None;
    }
    if extra.modules.is_some() {
        base.modules = extra.modules;
    }
    if extra.theme.is_some() {
        base.theme = extra.theme;
    }
    base.donut |= extra.donut;
    base.no_theme |= extra.no_theme;
    base.json |= extra.json;
    base.no_cache |= extra.no_cache;
    base.refresh |= extra.refresh;
    base.timing |= extra.timing;
    if extra.cache_dir.is_some() {
        base.cache_dir = extra.cache_dir;
    }
    if extra.format.is_some() {
        base.format = extra.format;
    }
    if extra.logo_image.is_some() {
        base.logo_image = extra.logo_image;
    }
    if extra.logo_protocol.is_some() {
        base.logo_protocol = extra.logo_protocol;
    }
    base.no_color |= extra.no_color;
}

fn expect_value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, i32> {
    if let Some(val) = args.next() {
        Ok(val)
    } else {
        println!("❌ {flag} requires a value");
        println!("⚠️ use --help for more info");
        Err(1)
    }
}

/// Splits a comma-separated module list and rejects names no module owns.
fn parse_module_list(flag: &str, value: &str) -> Result<Vec<String>, i32> {
    let entries: Vec<String> = value
        .split(',')
        .map(|item| item.trim().to_string())
        .filter(|item| !item.is_empty())
        .collect();

    for entry in &entries {
        if flag == "--modules" && entry.eq_ignore_ascii_case("break") {
            continue;
        }
        if !crate::core::is_known_module(entry) {
            let names = crate::core::module_names();
            let hint = crate::config::diagnostics::suggest(entry, &names)
                .map(|suggestion| format!(" (did you mean `{suggestion}`?)"))
                .unwrap_or_default();
            eprintln!("❌ Unknown module `{entry}` for {flag}{hint}");
            eprintln!("⚠️ valid modules: {}", names.join(", "));
            return Err(1);
        }
    }

    Ok(entries)
}

/// Renders completions for `shell`, or a usage message for unknown shells.
fn completions(shell: &str) -> String {
    crate::cli::completions::render(shell)
}

/// The full `--help` text, with its option block rendered from the CLI table.
pub fn help_text() -> String {
    let mut text = String::from(
        r#"🧠 infors — Minimal, Stylish System Info for Your Terminal

USAGE:
  infors [OPTIONS]
  infors config <SUBCOMMAND> [OPTIONS]
  infors cache <SUBCOMMAND> [OPTIONS]

SUBCOMMANDS:
  config path              Print the active config path (--shell for an export line)
  config init              Write the default config when missing (--force to overwrite)
  config check             Validate the config, reporting line:column on errors
  config edit              Open the config in $VISUAL / $EDITOR
  config show              Print the effective merged config as JSONC
  config schema            Print the bundled JSON Schema
  cache stats              What is cached: entries, bytes, age, TTL and state
  cache prune              Remove expired, corrupt and older-schema entries
  cache clear              Delete entries (--all, or --collector <name>)

OPTIONS:
"#,
    );
    text.push_str(&crate::cli::render_options());
    text.push_str(
        r#"
DESCRIPTION:
  infors is a modern, minimal, and the fastest system info tool,
  written in Rust, designed for terminal enthusiasts.

  It fetches and prints system information like:
    • OS, Kernel, Uptime
    • CPU, GPU, Memory, Disks
    • Shell, WM, DE, Theme
    • Resolution, Battery, Current Song

  🛠️  Configuration:
    • Linux:   ~/.config/infors/config.jsonc
    • Windows: %APPDATA%/infors/config.jsonc
    One JSONC file with inline comments covering flags and a Fastfetch-style modules array.
    Edit it to control appearance, spacing (via "break" entries), and output order.

EXAMPLES:
  infors                         🚀 Run normally with your config
  infors --init                  🔧 Create the default config file
  infors --ascii_distro arch     🎨 Use Arch logo manually
  infors --ascii_colors 2,7,3    🌈 Use custom colors
  infors --theme nord            🎨 Apply the Nord color theme
  infors --list-themes           🖌️  Preview every theme and its source
  infors --packages tiny         📦 Compact package summary for screenshots
  infors --only cpu,memory       🧩 Focus on specific modules temporarily
  infors --donut                 🍩 Spin the logo as a 3D donut
  infors --json                  🧾 Machine-readable output for scripts
  infors --timing                ⏱️  Show per-module wall time on stderr
  infors --refresh               🔄 Rebuild the on-disk cache
  infors --modules cpu,memory    🧩 Compose a layout on the fly (break adds a spacer)
  infors cache stats             💽 What is cached, and how big is it?
  infors cache prune             🧹 Reclaim expired and corrupt entries
  infors cache clear --all       🗑️  Delete everything in the cache
  infors --completions bash      🐚 Generate shell completions
  infors --list-options          📜 View all available configuration keys
  infors --list-options --json   🧾 The same reference as JSON
  infors config path             📍 Where does my config live?
  infors config check            ✅ Does my config parse?
  infors config show             👀 What values actually run?

TIPS:
  • Adjust styles in the `flags` section (e.g., ascii_distro, disk_display, battery_display)
  • Reorder entries in the `modules` array (use "break" for spacing)
  • Tweak `logo.padding` to add margins around the ASCII art

For more, see the README or run `infors --list-options`.
        "#,
    );
    text
}

pub fn print_help() {
    println!("{}", help_text());
}

#[allow(clippy::print_literal)]
/// One documented configuration option, as shown by `--list-options` and
/// emitted by `--list-options --json`.
pub struct OptionDoc {
    pub section: &'static str,
    pub key: &'static str,
    pub values: &'static str,
    pub description: &'static str,
}

/// One section of the `--list-options` reference.
struct SectionDoc {
    name: &'static str,
    title: &'static str,
    intro: &'static str,
    outro: &'static str,
}

const OPTION_SECTIONS: &[SectionDoc] = &[
    SectionDoc {
        name: "flags",
        title: "🖼️ flags — Display and Formatting Options",
        intro: "",
        outro: "",
    },
    SectionDoc {
        name: "cache",
        title: "💽 cache — On-Disk Cache",
        intro: "  Set a collector's TTL to 0 to keep it live.",
        outro: "",
    },
    SectionDoc {
        name: "logo",
        title: "🖼 logo — Logo Overrides",
        intro: "",
        outro: "",
    },
    SectionDoc {
        name: "modules",
        title: "🧱 modules — Output Order and Custom Rows",
        intro: "  Each entry is either:\n    • \"break\" — insert a blank spacer line\n    • { \"type\": <field>, \"key\": <label>, ... } — render a module",
        outro: "Add, remove, or duplicate modules to customize your output. Mix in \"break\" strings wherever you want spacing.",
    },
];

/// Every configuration option the reference documents, in display order.
pub const OPTION_DOCS: &[OptionDoc] = &[
    OptionDoc {
        section: "flags",
        key: "ascii_distro",
        values: "\"auto\" | <name>",
        description: "Which ASCII art to use. \"auto\" detects your distro or specify a distro name (e.g., \"arch\").",
    },
    OptionDoc {
        section: "flags",
        key: "ascii_colors",
        values: "\"distro\" | <list>",
        description: "Color palette for ASCII art. \"distro\" uses default, or provide a comma-separated list (e.g., \"1,2,3,4\").\nAn explicit list wins over the theme's ASCII slots.",
    },
    OptionDoc {
        section: "flags",
        key: "custom_ascii_path",
        values: "\"\" | <path>",
        description: "Path to a custom ASCII art file. Empty for default.",
    },
    OptionDoc {
        section: "flags",
        key: "battery_display",
        values: "\"off\" | \"bar\" | \"infobar\" | \"barinfo\"",
        description: "How to show battery info: none, bar only, info+bar, or bar+info.",
    },
    OptionDoc {
        section: "flags",
        key: "color_blocks",
        values: "<string>",
        description: "String used for color blocks (e.g., \"███\", \"###\").",
    },
    OptionDoc {
        section: "flags",
        key: "cpu_brand",
        values: "true | false",
        description: "Show CPU brand name.",
    },
    OptionDoc {
        section: "flags",
        key: "cpu_cores",
        values: "true | false",
        description: "Show CPU core count.",
    },
    OptionDoc {
        section: "flags",
        key: "cpu_frequency",
        values: "true | false",
        description: "Show CPU frequency.",
    },
    OptionDoc {
        section: "flags",
        key: "cpu_speed",
        values: "true | false",
        description: "Show CPU speed.",
    },
    OptionDoc {
        section: "flags",
        key: "cpu_temp",
        values: "\"C\" | \"F\"",
        description: "Temperature unit for CPU: Celsius or Fahrenheit.",
    },
    OptionDoc {
        section: "flags",
        key: "cpu_show_temp",
        values: "true | false",
        description: "Show CPU temperature.",
    },
    OptionDoc {
        section: "flags",
        key: "de_version",
        values: "true | false",
        description: "Show desktop environment version.",
    },
    OptionDoc {
        section: "flags",
        key: "distro_display",
        values: "\"name\" | \"name_version\" | \"name_arch\" | \"name_model\" | \"name_model_version\" | \"name_model_arch\" | \"name_model_version_arch\"",
        description: "How much detail to show for OS info.",
    },
    OptionDoc {
        section: "flags",
        key: "disk_display",
        values: "\"info\" | \"percentage\" | \"infobar\" | \"barinfo\" | \"bar\"",
        description: "Disk usage display style.",
    },
    OptionDoc {
        section: "flags",
        key: "disk_subtitle",
        values: "\"name\" | \"dir\" | \"none\" | \"mount\"",
        description: "Disk label: device, last dir, none, or full mount point.",
    },
    OptionDoc {
        section: "flags",
        key: "disk_paths",
        values: "[] | [<path>, ...]",
        description: "Mount points reported by the disk module. Empty means every real mount.",
    },
    OptionDoc {
        section: "flags",
        key: "layout_mode",
        values: "\"side-by-side\" | \"stacked\" | \"columns\"",
        description: "Layout mode: logo beside info, logo above info, or info in columns.",
    },
    OptionDoc {
        section: "flags",
        key: "columns",
        values: "<0-8>",
        description: "Column count for the columns layout; 0 picks a count from the terminal width.",
    },
    OptionDoc {
        section: "flags",
        key: "memory_percent",
        values: "true | false",
        description: "Show memory as percent.",
    },
    OptionDoc {
        section: "flags",
        key: "memory_unit",
        values: "\"mib\" | \"gib\" | \"kib\"",
        description: "Memory unit.",
    },
    OptionDoc {
        section: "flags",
        key: "package_managers",
        values: "\"off\" | \"on\" | \"tiny\"",
        description: "Package info: none, full, or compact.",
    },
    OptionDoc {
        section: "flags",
        key: "public_ip",
        values: "true | false",
        description: "Allow the public_ip module to make an outbound HTTPS request (default false).",
    },
    OptionDoc {
        section: "flags",
        key: "refresh_rate",
        values: "true | false",
        description: "Show display refresh rate.",
    },
    OptionDoc {
        section: "flags",
        key: "shell_path",
        values: "true | false",
        description: "Show full shell path.",
    },
    OptionDoc {
        section: "flags",
        key: "shell_version",
        values: "true | false",
        description: "Show shell version.",
    },
    OptionDoc {
        section: "flags",
        key: "uptime_shorthand",
        values: "\"full\" | \"tiny\" | \"seconds\"",
        description: "Uptime format: verbose, compact, or seconds only.",
    },
    OptionDoc {
        section: "flags",
        key: "os_age_shorthand",
        values: "\"full\" | \"tiny\" | \"seconds\"",
        description: "Format for the OS install age module.",
    },
    OptionDoc {
        section: "cache",
        key: "enabled",
        values: "true | false",
        description: "Cache slow, static collectors. Dynamic data (disk, memory, uptime, song) is never cached.",
    },
    OptionDoc {
        section: "cache",
        key: "ttl_seconds.de",
        values: "<seconds>",
        description: "Desktop name and version probe (default 86400).",
    },
    OptionDoc {
        section: "cache",
        key: "ttl_seconds.packages",
        values: "<seconds>",
        description: "Package counts (default 86400).",
    },
    OptionDoc {
        section: "cache",
        key: "ttl_seconds.theme",
        values: "<seconds>",
        description: "Desktop theme (default 3600).",
    },
    OptionDoc {
        section: "cache",
        key: "ttl_seconds.wm",
        values: "<seconds>",
        description: "Window manager (default 3600).",
    },
    OptionDoc {
        section: "cache",
        key: "ttl_seconds.wsl",
        values: "<seconds>",
        description: "Windows build behind WSL (default 86400).",
    },
    OptionDoc {
        section: "cache",
        key: "dir",
        values: "\"\" | <path>",
        description: "Cache directory. Empty uses the platform cache dir.",
    },
    OptionDoc {
        section: "cache",
        key: "max_bytes",
        values: "<bytes>",
        description: "Size cap for the whole cache directory (default 1048576). A write that would exceed it reclaims expired entries first, then evicts the oldest.\nSet it to 0 to keep the cache from writing anything.\nInspect with `infors cache stats`, reclaim with `infors cache prune`.",
    },
    OptionDoc {
        section: "logo",
        key: "type",
        values: "\"auto\" | \"file\" | \"image\"",
        description: "Select built-in art, load ASCII art from disk, or render an image logo.",
    },
    OptionDoc {
        section: "logo",
        key: "source",
        values: "<path>",
        description: "Path to a custom ASCII art file (type \"file\") or a PNG/PPM image (type \"image\").",
    },
    OptionDoc {
        section: "logo",
        key: "protocol",
        values: "\"auto\" | \"kitty\" | \"sixel\" | \"ascii\"",
        description: "Graphics protocol for image logos. \"auto\" detects kitty and sixel terminals; \"ascii\" falls back to the text logo.",
    },
    OptionDoc {
        section: "logo",
        key: "padding.top",
        values: "<number>",
        description: "Add blank lines above the ASCII logo.",
    },
    OptionDoc {
        section: "logo",
        key: "padding.right",
        values: "<number>",
        description: "Add spacing between the ASCII logo and information column.",
    },
    OptionDoc {
        section: "logo",
        key: "padding.left",
        values: "<number>",
        description: "Indent the ASCII logo horizontally.",
    },
    OptionDoc {
        section: "modules",
        key: "type",
        values: "<field>",
        description: "Collector name such as titles, distro, cpu or a custom row.",
    },
    OptionDoc {
        section: "modules",
        key: "key",
        values: "<label>",
        description: "Optional label; set to \"\" for no label. Wins over label.",
    },
    OptionDoc {
        section: "modules",
        key: "label",
        values: "<label>",
        description: "Alias for key, used when key is absent.",
    },
    OptionDoc {
        section: "modules",
        key: "field",
        values: "<field>",
        description: "Alias for type, used when type is absent.",
    },
    OptionDoc {
        section: "modules",
        key: "format",
        values: "<text>",
        description: "Text printed verbatim when type is \"custom\".",
    },
    OptionDoc {
        section: "modules",
        key: "text",
        values: "<text>",
        description: "Alias for format, used when format is absent.",
    },
];

/// Renders the human-readable configuration reference printed by
/// `infors --list-options`.
pub fn render_options_reference() -> String {
    let mut out = String::new();
    out.push_str("\n📄 infors Configuration Options Reference\n");
    out.push_str("──────────────────────────────────────────────\n\n");
    out.push_str("📁 infors stores everything in a single JSONC file:\n");
    out.push_str("  • Linux:   ~/.config/infors/config.jsonc\n");
    out.push_str("  • Windows: %APPDATA%/infors/config.jsonc\n\n");
    out.push_str("🗂️  Sections inside config.jsonc:\n");
    out.push_str("  • 🖼️ flags — Display and formatting options\n");
    out.push_str("  • 💽 cache — Optional on-disk cache for slow collectors\n");
    out.push_str("  • 🖼 logo — Logo source, image protocol and padding\n");
    out.push_str("  • 🧱 modules — Output order and custom rows\n");

    for section in OPTION_SECTIONS {
        out.push_str("──────────────────────────────────────────────\n");
        out.push_str(section.title);
        out.push('\n');
        out.push_str("──────────────────────────────────────────────\n");
        if !section.intro.is_empty() {
            out.push_str(section.intro);
            out.push('\n');
        }
        for doc in OPTION_DOCS.iter().filter(|doc| doc.section == section.name) {
            out.push_str(&format!("  {:<20} = {}\n", doc.key, doc.values));
            for line in doc.description.lines() {
                out.push_str(&format!("      {line}\n"));
            }
            out.push('\n');
        }
        if !section.outro.is_empty() {
            out.push_str(section.outro);
            out.push_str("\n\n");
        }
    }

    out.push_str("──────────────────────────────────────────────\n");
    out.push_str("✏️  Edit config.jsonc in your favorite text editor. Inline comments explain each option in detail.\n");
    out
}

/// Renders the configuration reference as JSON for scripts.
pub fn render_options_json() -> String {
    let sections: Vec<serde_json::Value> = OPTION_SECTIONS
        .iter()
        .map(|section| {
            let options: Vec<serde_json::Value> = OPTION_DOCS
                .iter()
                .filter(|doc| doc.section == section.name)
                .map(|doc| {
                    serde_json::json!({
                        "key": doc.key,
                        "values": doc.values,
                        "description": doc.description,
                    })
                })
                .collect();
            serde_json::json!({
                "name": section.name,
                "title": section.title,
                "options": options,
            })
        })
        .collect();
    crate::formats::render_json(&serde_json::json!({ "sections": sections }))
}

pub fn list_options() {
    print!("{}", render_options_reference());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(items: &[&str]) -> Result<CliOverrides, i32> {
        handle_args(items.iter().map(|item| item.to_string()))
    }

    #[test]
    fn no_arguments_yield_default_overrides() {
        let overrides = parse(&[]).expect("empty argv is valid");
        assert!(overrides.flags.is_empty());
        assert!(!overrides.json && !overrides.donut && !overrides.no_color);
    }

    #[test]
    fn existing_flags_keep_their_meaning() {
        let overrides = parse(&[
            "--memory-unit",
            "gib",
            "--only",
            "cpu, memory",
            "--hide",
            "song",
            "--json",
            "--no-color",
        ])
        .expect("valid flags");

        assert_eq!(
            overrides.flags.get("memory_unit").map(String::as_str),
            Some("gib")
        );
        assert_eq!(
            overrides.only_modules.as_deref(),
            Some(&["cpu".to_string(), "memory".to_string()][..])
        );
        assert!(overrides.hide_modules.contains("song"));
        assert!(overrides.json);
        assert!(overrides.no_color);
    }

    #[test]
    fn boolean_toggles_still_pair_up() {
        let overrides = parse(&["--no-cpu-brand", "--shell-path"]).expect("valid flags");
        assert_eq!(
            overrides.flags.get("cpu_brand").map(String::as_str),
            Some("false")
        );
        assert_eq!(
            overrides.flags.get("shell_path").map(String::as_str),
            Some("true")
        );
    }

    #[test]
    fn split_keeps_global_flags_out_of_the_subcommand() {
        let rest: Vec<String> = ["show", "--memory-unit", "gib", "--only", "cpu"]
            .iter()
            .map(|item| item.to_string())
            .collect();
        let (sub_args, flag_args) = split_config_args(&rest);

        assert_eq!(sub_args, vec!["show".to_string()]);
        assert_eq!(
            flag_args,
            vec![
                "--memory-unit".to_string(),
                "gib".to_string(),
                "--only".to_string(),
                "cpu".to_string()
            ]
        );
    }

    #[test]
    fn split_keeps_subcommand_only_flags_in_place() {
        let rest: Vec<String> = ["init", "--force", "--no-config"]
            .iter()
            .map(|item| item.to_string())
            .collect();
        let (sub_args, flag_args) = split_config_args(&rest);
        assert_eq!(sub_args, vec!["init".to_string(), "--force".to_string()]);
        assert_eq!(flag_args, vec!["--no-config".to_string()]);
    }

    #[test]
    fn config_subcommands_do_not_swallow_trailing_flags() {
        let overrides = parse(&[
            "config",
            "show",
            "--no-config",
            "--memory-unit",
            "gib",
            "--only",
            "cpu,memory",
        ]);
        assert_eq!(overrides.err(), Some(0));
    }

    #[test]
    fn theme_flags_after_config_still_reach_the_command() {
        assert_eq!(
            parse(&["config", "show", "--no-config", "--theme", "nord"]).err(),
            Some(0)
        );
        assert_eq!(
            parse(&["--theme", "nord", "config", "show", "--no-config"]).err(),
            Some(0)
        );
    }

    #[test]
    fn config_errors_keep_the_exit_code_of_usage_problems() {
        assert_eq!(parse(&["config"]).err(), Some(0));
        assert_eq!(parse(&["config", "nope"]).err(), Some(1));
        assert_eq!(parse(&["config", "show", "--bogus"]).err(), Some(1));
    }

    #[test]
    fn split_keeps_cache_subcommand_flags_separate() {
        let rest: Vec<String> = ["clear", "--collector", "theme", "--cache-dir", "/tmp/c"]
            .iter()
            .map(|item| item.to_string())
            .collect();
        let (sub_args, flag_args) = split_cache_args(&rest);

        assert_eq!(
            sub_args,
            vec![
                "clear".to_string(),
                "--collector".to_string(),
                "theme".to_string()
            ]
        );
        assert_eq!(
            flag_args,
            vec!["--cache-dir".to_string(), "/tmp/c".to_string()]
        );
    }

    #[test]
    fn cache_subcommands_dispatch_hermetically() {
        let dir = crate::test_utils::TempDir::new("cache-dispatch");
        let marker = dir.write("cache/.keep", "");
        let path = marker
            .parent()
            .expect("cache dir")
            .to_str()
            .expect("utf-8 path")
            .to_string();

        assert_eq!(
            parse(&[
                "cache",
                "stats",
                "--no-config",
                "--cache-dir",
                path.as_str()
            ])
            .err(),
            Some(0)
        );
        assert_eq!(parse(&["cache"]).err(), Some(0));
        assert_eq!(parse(&["cache", "nope"]).err(), Some(1));
        assert_eq!(parse(&["cache", "clear", "--bogus"]).err(), Some(1));
    }

    #[test]
    fn completions_mention_the_config_subcommands() {
        let bash = completions("bash");
        for word in ["config", "path", "check", "show", "schema"] {
            assert!(bash.contains(word), "bash completion missing {word}");
        }
        let fish = completions("fish");
        assert!(fish.contains("__fish_seen_subcommand_from config"));
        assert!(fish.contains("-l shell"));
        assert!(completions("tcsh").contains("Unsupported shell"));

        for word in ["cache", "stats", "clear", "prune", "--collector"] {
            assert!(bash.contains(word), "bash completion missing {word}");
        }
        assert!(fish.contains("__fish_use_subcommand\" -a cache"));
    }

    #[test]
    fn options_reference_covers_every_schema_key() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../schema.json")).expect("schema.json");
        let text = render_options_reference();
        let json = render_options_json();
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        let sections = parsed["sections"].as_array().expect("sections");
        let keys_for = |name: &str| -> Vec<String> {
            sections
                .iter()
                .find(|section| section["name"] == name)
                .expect("section")["options"]
                .as_array()
                .expect("options")
                .iter()
                .map(|option| option["key"].as_str().expect("key").to_string())
                .collect()
        };

        let flags = keys_for("flags");
        for key in schema["properties"]["flags"]["properties"]
            .as_object()
            .expect("flags")
            .keys()
        {
            assert!(
                flags.iter().any(|seen| seen == key),
                "flags.{key} missing from --list-options"
            );
            assert!(text.contains(key), "flags.{key} missing from the text");
        }

        let cache = keys_for("cache");
        for key in schema["properties"]["cache"]["properties"]
            .as_object()
            .expect("cache")
            .keys()
        {
            if key == "ttl_seconds" {
                for child in
                    schema["properties"]["cache"]["properties"]["ttl_seconds"]["properties"]
                        .as_object()
                        .expect("ttl_seconds")
                        .keys()
                {
                    let full = format!("ttl_seconds.{child}");
                    assert!(cache.contains(&full), "{full} missing from --list-options");
                    assert!(text.contains(&full), "{full} missing from the text");
                }
            } else {
                assert!(
                    cache.contains(key),
                    "cache.{key} missing from --list-options"
                );
                assert!(text.contains(key), "cache.{key} missing from the text");
            }
        }

        let logo = keys_for("logo");
        for key in schema["properties"]["logo"]["properties"]
            .as_object()
            .expect("logo")
            .keys()
        {
            if key == "padding" {
                for child in schema["properties"]["logo"]["properties"]["padding"]["properties"]
                    .as_object()
                    .expect("padding")
                    .keys()
                {
                    let full = format!("padding.{child}");
                    assert!(logo.contains(&full), "{full} missing from --list-options");
                    assert!(text.contains(&full), "{full} missing from the text");
                }
            } else {
                assert!(logo.contains(key), "logo.{key} missing from --list-options");
                assert!(text.contains(key), "logo.{key} missing from the text");
            }
        }

        let modules = keys_for("modules");
        for key in schema["properties"]["modules"]["items"]["oneOf"][1]["properties"]
            .as_object()
            .expect("modules")
            .keys()
        {
            assert!(
                modules.contains(key),
                "modules.{key} missing from --list-options"
            );
            assert!(text.contains(key), "modules.{key} missing from the text");
        }

        assert!(
            !text.contains("keyColor"),
            "keyColor is not a supported module key"
        );
        assert!(
            !json.contains("keyColor"),
            "keyColor is not a supported module key"
        );
    }

    #[test]
    fn options_json_lists_every_documented_option() {
        let json = render_options_json();
        assert!(!json.contains('\x1b'));
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        let sections = parsed["sections"].as_array().expect("sections");
        assert_eq!(sections.len(), OPTION_SECTIONS.len());
        let total: usize = sections
            .iter()
            .map(|section| section["options"].as_array().expect("options").len())
            .sum();
        assert_eq!(total, OPTION_DOCS.len());
        for doc in OPTION_DOCS {
            let section = sections
                .iter()
                .find(|section| section["name"] == doc.section)
                .expect("section");
            assert!(
                section["options"]
                    .as_array()
                    .expect("options")
                    .iter()
                    .any(|option| option["key"] == doc.key
                        && option["values"] == doc.values
                        && option["description"] == doc.description),
                "{} missing from the JSON reference",
                doc.key
            );
        }
    }

    #[test]
    fn modules_accept_break_while_only_and_hide_reject_it() {
        let overrides = parse(&["--modules", "cpu,break,memory"]).expect("valid modules");
        assert_eq!(
            overrides.modules,
            Some(vec![
                "cpu".to_string(),
                "break".to_string(),
                "memory".to_string()
            ])
        );
        assert_eq!(parse(&["--only", "break"]).err(), Some(1));
        assert_eq!(parse(&["--hide", "break"]).err(), Some(1));
    }

    #[test]
    fn json_requests_are_detected_in_any_position() {
        let args = |items: &[&str]| {
            items
                .iter()
                .map(|item| item.to_string())
                .collect::<Vec<_>>()
        };
        assert!(args_request_json(&args(&["--json", "--list-modules"])));
        assert!(args_request_json(&args(&["--list-modules", "--json"])));
        assert!(args_request_json(&args(&[
            "--format",
            "json",
            "--list-themes"
        ])));
        assert!(args_request_json(&args(&[
            "--list-themes",
            "--format",
            "JSON"
        ])));
        assert!(!args_request_json(&args(&["--list-modules"])));
        assert!(!args_request_json(&args(&["--format", "markdown"])));
        assert!(!args_request_json(&args(&["--config", "--json"])));
    }

    #[test]
    fn wants_json_honors_both_spellings() {
        let mut overrides = CliOverrides::default();
        assert!(!wants_json(&overrides));
        overrides.json = true;
        assert!(wants_json(&overrides));
        overrides.json = false;
        overrides.format = Some("json".to_string());
        assert!(wants_json(&overrides));
        overrides.format = Some("markdown".to_string());
        assert!(!wants_json(&overrides));
    }
}
