//! End-to-end tests that drive the real `infors` binary.
//!
//! Every test gets its own sandbox directory and points `XDG_CONFIG_HOME`,
//! `HOME`, `APPDATA` and friends at it, so nothing here reads or writes the
//! developer's real config or cache. Output is captured through `Output`, so
//! the assertions cover exactly what a user (or a script) would see.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Path to the binary Cargo built for this test run.
const BIN: &str = env!("CARGO_BIN_EXE_infors");

/// Every top-level key `--json` emits, frozen on purpose: consumers script
/// against this set, so a rename is a breaking change and must be deliberate.
const JSON_KEYS: &[&str] = &[
    "battery",
    "colors",
    "cpu",
    "de",
    "disk",
    "distro",
    "extras",
    "gpu",
    "hostname",
    "kernel",
    "memory",
    "model",
    "os",
    "os_age",
    "packages",
    "resolution",
    "shell",
    "song",
    "theme",
    "uptime",
    "username",
    "wm",
];

/// A throwaway directory with an isolated home and config tree.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new(label: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .subsec_nanos();
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "infors-cli-{label}-{}-{stamp}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create sandbox");
        Self { root }
    }

    fn root(&self) -> &Path {
        &self.root
    }

    fn config_home(&self) -> PathBuf {
        self.root.join("config")
    }

    fn write(&self, name: &str, contents: &str) -> PathBuf {
        let path = self.root.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(&path, contents).expect("write fixture");
        path
    }

    /// Writes a user theme into the sandbox themes directory. `run` points
    /// `INFORS_THEMES_DIR` there, so the test does not depend on where the
    /// platform config directory lives.
    fn write_theme(&self, name: &str, contents: &str) {
        self.write(&format!("themes/{name}"), contents);
    }

    fn run(&self, args: &[&str]) -> Output {
        self.run_with_path(args, None)
    }

    fn run_with_path(&self, args: &[&str], path: Option<&str>) -> Output {
        let envs: Vec<(&str, &str)> = path.map(|p| ("PATH", p)).into_iter().collect();
        self.run_with_env(args, &envs)
    }

    fn run_with_env(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let mut command = Command::new(BIN);
        command
            .args(args)
            .env("XDG_CONFIG_HOME", self.config_home())
            .env("APPDATA", self.root.join("appdata"))
            .env("LOCALAPPDATA", self.root.join("localappdata"))
            .env("HOME", self.root.join("home"))
            .env("USERPROFILE", self.root.join("home"))
            .env("INFORS_THEMES_DIR", self.root.join("themes"))
            .env_remove("NO_COLOR")
            .env_remove("VISUAL")
            .env_remove("EDITOR")
            .env_remove("COLORFGBG")
            .env_remove("INFORS_TERMINAL_PALETTE")
            .stdin(Stdio::null());
        for (key, value) in envs {
            command.env(key, value);
        }
        command.output().expect("spawn infors")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "expected success, got {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        stdout(output),
        stderr(output)
    );
}

fn assert_failure(output: &Output) {
    assert!(
        !output.status.success(),
        "expected failure, got success\nstdout:\n{}\nstderr:\n{}",
        stdout(output),
        stderr(output)
    );
}

fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn schema() -> serde_json::Value {
    let raw = std::fs::read_to_string(manifest_dir().join("schema.json"))
        .expect("read bundled schema.json");
    serde_json::from_str(&raw).expect("schema.json is valid JSON")
}

/// Drops CSI SGR sequences so assertions can match visible text.
fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Parses the `--timing` table from stderr into `module -> cached`.
fn timing_table(stderr: &str) -> BTreeMap<String, bool> {
    let mut table = BTreeMap::new();
    for line in stderr.lines() {
        let columns: Vec<&str> = line.split_whitespace().collect();
        if columns.len() == 3 && columns[1].parse::<f64>().is_ok() {
            table.insert(columns[0].to_string(), columns[2] == "yes");
        }
    }
    table
}

#[test]
fn json_output_parses_and_keeps_a_stable_key_set() {
    let sandbox = Sandbox::new("json-keys");
    let output = sandbox.run(&["--no-config", "--json", "--no-cache"]);
    assert_success(&output);

    let value: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("stdout is a single JSON document");
    let object = value.as_object().expect("top level is an object");

    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys, JSON_KEYS,
        "the --json key set is a public contract; update consumers deliberately"
    );

    // Values are typed consistently: strings or null for scalar fields, arrays
    // for the list fields, an object for `extras`.
    for key in ["username", "hostname", "os", "distro", "cpu", "memory"] {
        assert!(
            object[key].is_string() || object[key].is_null(),
            "{key} must be a string or null, got {}",
            object[key]
        );
    }
    assert!(object["gpu"].is_array() || object["gpu"].is_null());
    assert!(object["disk"].is_array() || object["disk"].is_null());
    assert!(object["extras"].is_object());
}

#[test]
fn first_run_json_keeps_config_creation_notice_out_of_stdout() {
    let sandbox = Sandbox::new("json-first-run");
    let args = ["--json", "--no-cache"];

    let cold = sandbox.run(&args);
    assert_success(&cold);
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&cold)).expect("first-run stdout is a single JSON document");
    assert!(value.is_object());
    assert!(
        stderr(&cold).contains("Created missing config: config.jsonc"),
        "configuration creation should be reported on stderr: {}",
        stderr(&cold)
    );

    let warm = sandbox.run(&args);
    assert_success(&warm);
    serde_json::from_str::<serde_json::Value>(&stdout(&warm))
        .expect("subsequent stdout is a single JSON document");
    assert!(!stderr(&warm).contains("Created missing config"));
}

#[test]
fn json_output_matches_the_bundled_schema() {
    let sandbox = Sandbox::new("json-schema");
    let output = sandbox.run(&["--no-config", "--json", "--no-cache"]);
    assert_success(&output);
    let instance: serde_json::Value =
        serde_json::from_str(&stdout(&output)).expect("stdout is JSON");

    let schema = schema();
    let definition = &schema["$defs"]["output"];
    let properties = definition["properties"]
        .as_object()
        .expect("$defs.output.properties exists");
    let required = definition["required"]
        .as_array()
        .expect("$defs.output.required exists");

    let mut declared: Vec<&str> = properties.keys().map(String::as_str).collect();
    declared.sort_unstable();
    let mut actual: Vec<&str> = instance
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    actual.sort_unstable();

    assert_eq!(
        declared, actual,
        "schema.json $defs.output drifted from the binary's --json output"
    );
    for key in required {
        let key = key.as_str().expect("required entries are strings");
        assert!(
            instance.get(key).is_some(),
            "schema requires `{key}` but the binary omits it"
        );
    }
}

#[test]
fn list_themes_prints_every_documented_theme() {
    let sandbox = Sandbox::new("list-themes");
    let output = sandbox.run(&["--list-themes"]);
    assert_success(&output);
    let listing = strip_ansi(&stdout(&output));

    let schema = schema();
    let names = schema["properties"]["theme"]["anyOf"][0]["enum"]
        .as_array()
        .expect("schema enumerates bundled theme names");
    for name in names {
        let name = name.as_str().expect("theme names are strings");
        assert!(
            listing
                .lines()
                .any(|line| line.starts_with(name) && line.contains("bundled")),
            "`--list-themes` must show `{name}` marked bundled\n{listing}"
        );
    }
}

#[test]
fn theme_flag_colors_the_output() {
    let sandbox = Sandbox::new("theme-flag");
    let nord = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "titles",
        "--theme",
        "nord",
    ]);
    assert_success(&nord);
    assert!(
        stdout(&nord).contains("\u{1b}[1;38;5;110m"),
        "nord's title color should reach stdout: {:?}",
        stdout(&nord)
    );
}

#[test]
fn user_theme_file_drives_the_output() {
    let sandbox = Sandbox::new("theme-user-file");
    sandbox.write_theme(
        "custom.jsonc",
        r#"{
            "name": "custom",
            "description": "integration-test palette",
            "palette": {
                "title": "\u001b[1;38;5;201m",
                "label": "\u001b[38;5;202m",
                "value": "\u001b[0;38;5;203m",
                "accent": "\u001b[38;5;204m",
                "key": "\u001b[38;5;202m",
                "separator": "\u001b[38;5;240m",
                "error": "\u001b[38;5;131m",
                "warn": "\u001b[38;5;186m",
                "ascii": [
                    "\u001b[38;5;201m", "\u001b[38;5;202m", "\u001b[38;5;203m", "\u001b[38;5;204m",
                    "\u001b[38;5;205m", "\u001b[38;5;206m", "\u001b[38;5;207m", "\u001b[38;5;208m"
                ]
            }
        }"#,
    );

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "titles",
        "--theme",
        "custom",
    ]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("\u{1b}[1;38;5;201m"),
        "the user theme's title color should reach stdout: {:?}",
        stdout(&output)
    );
    assert!(
        !stderr(&output).contains("Theme file"),
        "a complete user theme must not warn: {:?}",
        stderr(&output)
    );

    let listing = sandbox.run(&["--list-themes"]);
    assert_success(&listing);
    let listing = strip_ansi(&stdout(&listing));
    assert!(
        listing
            .lines()
            .any(|line| line.starts_with("custom") && line.contains("user")),
        "`--list-themes` should mark the user theme:\n{listing}"
    );
}

#[test]
fn broken_user_theme_warns_and_falls_back_to_default() {
    let sandbox = Sandbox::new("theme-user-broken");
    sandbox.write_theme("oops.jsonc", r#"{ palette: { title: 42 } }"#);

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "titles",
        "--theme",
        "oops",
    ]);
    assert_success(&output);

    let err = stderr(&output);
    assert!(err.contains("oops.jsonc"), "stderr was: {err}");
    assert!(err.contains("palette.title"), "stderr was: {err}");
    assert!(err.contains("expected a string"), "stderr was: {err}");
    assert!(
        err.contains("falls back to \"default\""),
        "stderr was: {err}"
    );
}

#[test]
fn theme_precedence_is_cli_then_config_then_no_theme() {
    let sandbox = Sandbox::new("theme-precedence");
    let config = sandbox.write("themed.jsonc", r#"{ theme: "gruvbox-dark" }"#);

    let from_config = sandbox.run(&[
        "--config",
        config.to_str().unwrap(),
        "--no-cache",
        "--modules",
        "titles",
    ]);
    assert_success(&from_config);
    assert!(
        stdout(&from_config).contains("\u{1b}[1;38;5;208m"),
        "the config theme should apply when there is no --theme"
    );

    let cli_wins = sandbox.run(&[
        "--config",
        config.to_str().unwrap(),
        "--no-cache",
        "--modules",
        "titles",
        "--theme",
        "nord",
    ]);
    assert_success(&cli_wins);
    let cli_output = stdout(&cli_wins);
    assert!(
        cli_output.contains("\u{1b}[1;38;5;110m"),
        "--theme must beat the config file"
    );
    assert!(
        !cli_output.contains("\u{1b}[1;38;5;208m"),
        "the config theme must not leak through --theme"
    );

    let suppressed = sandbox.run(&[
        "--config",
        config.to_str().unwrap(),
        "--no-cache",
        "--modules",
        "titles",
        "--theme",
        "nord",
        "--no-theme",
    ]);
    assert_success(&suppressed);
    let suppressed_output = stdout(&suppressed);
    assert!(
        !suppressed_output.contains("\u{1b}[1;38;5;110m")
            && !suppressed_output.contains("\u{1b}[1;38;5;208m"),
        "--no-theme must fall back to the built-in palette: {suppressed_output:?}"
    );
}

#[test]
fn unknown_theme_is_a_usage_error() {
    let sandbox = Sandbox::new("theme-unknown");
    let output = sandbox.run(&["--no-config", "--theme", "nrod"]);
    assert_failure(&output);
    let err = stderr(&output);
    assert!(err.contains("Unknown theme"), "stderr was: {err}");
    assert!(err.contains("Did you mean"), "stderr was: {err}");
}

#[test]
fn config_path_reports_the_active_file() {
    let sandbox = Sandbox::new("config-path");
    let custom = sandbox.root().join("custom.jsonc");

    let output = sandbox.run(&["config", "path", "--config", custom.to_str().unwrap()]);
    assert_success(&output);
    assert_eq!(stdout(&output).trim(), custom.to_str().unwrap());

    let exported = sandbox.run(&[
        "config",
        "path",
        "--shell",
        "--config",
        custom.to_str().unwrap(),
    ]);
    assert_success(&exported);
    assert!(
        stdout(&exported).starts_with("export XDG_CONFIG_HOME="),
        "stdout was: {}",
        stdout(&exported)
    );
}

// `dirs::config_dir` resolves through the OS on Windows (SHGetKnownFolderPath),
// so tests cannot redirect it with APPDATA; the default-location behaviour is
// covered on Unix, where XDG_CONFIG_HOME/HOME are honoured.
#[cfg(unix)]
#[test]
fn config_init_writes_the_default_config_once() {
    let sandbox = Sandbox::new("config-init");
    let path = sandbox.run(&["config", "path"]);
    assert_success(&path);
    let config_path = PathBuf::from(stdout(&path).trim());
    assert!(!config_path.exists());

    let first = sandbox.run(&["config", "init"]);
    assert_success(&first);
    assert!(
        config_path.exists(),
        "init should create the default config"
    );

    std::fs::write(&config_path, "{ flags: { memory_unit: \"gib\" } }").expect("customize");
    let second = sandbox.run(&["config", "init"]);
    assert_success(&second);
    assert!(
        stdout(&second).contains("already exists"),
        "a second init must not overwrite: {}",
        stdout(&second)
    );
    assert!(
        std::fs::read_to_string(&config_path)
            .expect("read")
            .contains("gib")
    );

    let forced = sandbox.run(&["config", "init", "--force"]);
    assert_success(&forced);
    assert!(
        std::fs::read_to_string(&config_path)
            .expect("read")
            .contains("Unified configuration for infors"),
        "--force should restore the bundled defaults"
    );
}

#[test]
fn bundled_default_config_checks_without_warnings() {
    let sandbox = Sandbox::new("default-check");

    // `show --no-config` serializes the merged built-in defaults, so checking
    // that round-trip proves the bundled config has no unknown keys without
    // depending on the platform config directory.
    let shown = sandbox.run(&["config", "show", "--no-config"]);
    assert_success(&shown);
    let defaults = sandbox.write("defaults.jsonc", &stdout(&shown));

    let check = sandbox.run(&["config", "check", "--config", defaults.to_str().unwrap()]);
    assert_success(&check);
    assert!(
        stdout(&check).contains("Config OK"),
        "stdout was: {}",
        stdout(&check)
    );
    assert!(
        stderr(&check).is_empty(),
        "the bundled config must not produce warnings:\n{}",
        stderr(&check)
    );
}

#[test]
fn config_check_points_at_the_broken_line_and_column() {
    let sandbox = Sandbox::new("config-check");
    let broken = sandbox.write(
        "broken.jsonc",
        "{\n  \"flags\": {\n    \"cpu_brand\": 1\n  }\n}\n",
    );

    let output = sandbox.run(&["config", "check", "--config", broken.to_str().unwrap()]);
    assert_failure(&output);
    let err = stderr(&output);
    let expected = format!("{}:3:18", broken.display());
    assert!(
        err.contains(&expected),
        "expected `{expected}` in the diagnostic:\n{err}"
    );
    assert!(
        err.contains("cpu_brand"),
        "the offending key is missing:\n{err}"
    );
    assert!(
        err.contains("hint:"),
        "the diagnostic should include a hint:\n{err}"
    );

    let valid = sandbox.write("valid.jsonc", "{ flags: { memory_unit: \"gib\" } }");
    let ok = sandbox.run(&["config", "check", "--config", valid.to_str().unwrap()]);
    assert_success(&ok);
    assert!(stderr(&ok).is_empty(), "stderr was: {}", stderr(&ok));
}

fn has_file_line_column(text: &str, path: &Path) -> bool {
    let prefix = format!("{}:", path.display());
    let Some(rest) = text.split_once(&prefix).map(|(_, rest)| rest) else {
        return false;
    };
    let mut parts = rest.splitn(3, ':');
    let line = parts.next().unwrap_or_default();
    let column = parts.next().unwrap_or_default();
    let line_digits = line.chars().take_while(char::is_ascii_digit).count();
    let column_digits = column.chars().take_while(char::is_ascii_digit).count();
    line_digits > 0 && line.len() == line_digits && column_digits > 0
}

#[test]
fn config_check_reports_malformed_jsonc_with_file_line_column() {
    let sandbox = Sandbox::new("config-check-malformed");
    let broken = sandbox.write(
        "malformed.jsonc",
        "{\n  \"flags\" { \"memory_unit\": \"gib\" }\n}\n",
    );

    let output = sandbox.run(&["config", "check", "--config", broken.to_str().unwrap()]);
    assert_failure(&output);
    let err = stderr(&output);
    assert!(
        has_file_line_column(&err, &broken),
        "expected `path:line:column` on stderr:\n{err}"
    );
    assert!(
        err.contains("hint:"),
        "the malformed-file diagnostic should include a hint:\n{err}"
    );
    assert!(
        !stdout(&output).contains("Config OK"),
        "a malformed file must not be reported as OK:\n{}",
        stdout(&output)
    );
}

#[test]
fn config_check_warns_on_unknown_keys_and_modules_but_succeeds() {
    let sandbox = Sandbox::new("config-check-warnings");
    let fixture = sandbox.write(
        "warnings.jsonc",
        "{\n  \"bogus_root\": true,\n  \"modules\": [ { \"type\": \"not_a_module\" } ]\n}\n",
    );

    let output = sandbox.run(&["config", "check", "--config", fixture.to_str().unwrap()]);
    assert_success(&output);
    let out = stdout(&output);
    assert!(
        out.contains("Config OK with 2 warning(s)"),
        "warnings must not turn into errors:\n{out}"
    );
    let err = stderr(&output);
    assert!(err.contains("bogus_root"), "stderr was:\n{err}");
    assert!(err.contains("not_a_module"), "stderr was:\n{err}");
}

#[test]
fn config_show_merges_the_file_over_the_defaults() {
    let sandbox = Sandbox::new("config-show");
    let fixture = sandbox.write("show.jsonc", r#"{ flags: { memory_unit: "gib" } }"#);

    let merged = sandbox.run(&["config", "show", "--config", fixture.to_str().unwrap()]);
    assert_success(&merged);
    let body = stdout(&merged);
    assert!(body.contains("Effective infors configuration"), "{body}");
    assert!(body.contains("\"memory_unit\": \"gib\""), "{body}");
    assert!(body.contains("\"modules\""), "{body}");

    let defaults = sandbox.run(&["config", "show", "--no-config"]);
    assert_success(&defaults);
    assert!(
        stdout(&defaults).contains("\"memory_unit\": \"mib\""),
        "built-in defaults should be shown:\n{}",
        stdout(&defaults)
    );
}

#[test]
fn config_schema_serves_the_bundled_schema() {
    let sandbox = Sandbox::new("config-schema");
    let output = sandbox.run(&["config", "schema"]);
    assert_success(&output);

    let bundled =
        std::fs::read_to_string(manifest_dir().join("schema.json")).expect("read schema.json");
    assert_eq!(stdout(&output).trim_end(), bundled.trim_end());
}

#[test]
fn config_edit_without_an_editor_fails_with_a_pointer() {
    let sandbox = Sandbox::new("config-edit");
    let fixture = sandbox.write("edit.jsonc", "{}");

    let output = sandbox.run(&["config", "edit", "--config", fixture.to_str().unwrap()]);
    assert_failure(&output);
    let err = stderr(&output);
    assert!(err.contains("No editor configured"), "stderr was: {err}");
    assert!(
        err.contains(fixture.to_str().unwrap()),
        "the diagnostic should name the file:\n{err}"
    );
}

#[test]
fn timing_writes_to_stderr_and_leaves_stdout_alone() {
    let sandbox = Sandbox::new("timing");
    let args = ["--no-config", "--no-cache", "--modules", "titles,distro"];

    let plain = sandbox.run(&args);
    assert_success(&plain);
    assert!(
        stderr(&plain).is_empty(),
        "no --timing, no stderr: {}",
        stderr(&plain)
    );

    let mut timed_args = args.to_vec();
    timed_args.push("--timing");
    let timed = sandbox.run(&timed_args);
    assert_success(&timed);
    assert_eq!(
        stdout(&plain),
        stdout(&timed),
        "--timing must not touch stdout"
    );
    let err = stderr(&timed);
    assert!(err.contains("Time (ms)"), "timing table missing:\n{err}");
    assert!(err.contains("total"), "timing total missing:\n{err}");

    let json = sandbox.run(&["--no-config", "--json", "--no-cache", "--timing"]);
    assert_success(&json);
    serde_json::from_str::<serde_json::Value>(&stdout(&json))
        .expect("--timing must not corrupt --json stdout");
    assert!(stderr(&json).contains("Time (ms)"));
}

#[test]
fn warm_cache_serves_static_modules_and_never_caches_dynamic_ones() {
    let sandbox = Sandbox::new("cache");
    let cache = sandbox.root().join("cache");
    let cache_dir = cache.to_str().unwrap().to_string();
    let args = [
        "--no-config",
        "--json",
        "--timing",
        "--cache-dir",
        cache_dir.as_str(),
    ];

    let cold = sandbox.run(&args);
    assert_success(&cold);
    let warm = sandbox.run(&args);
    assert_success(&warm);

    let cold_timing = timing_table(&stderr(&cold));
    let warm_timing = timing_table(&stderr(&warm));
    assert!(!warm_timing.is_empty(), "no timing rows were parsed");

    let cached_static: Vec<&str> = ["packages", "theme", "wm"]
        .into_iter()
        .filter(|name| warm_timing.get(*name) == Some(&true))
        .collect();
    assert!(
        !cached_static.is_empty(),
        "the warm run served no cached module:\n{}",
        stderr(&warm)
    );
    for name in &cached_static {
        assert_eq!(
            cold_timing.get(*name),
            Some(&false),
            "`{name}` was already cached on a cold cache directory"
        );
    }

    let cold_json: serde_json::Value =
        serde_json::from_str(&stdout(&cold)).expect("cold stdout is JSON");
    let warm_json: serde_json::Value =
        serde_json::from_str(&stdout(&warm)).expect("warm stdout is JSON");

    for name in ["memory", "uptime", "disk"] {
        let (Some(cached), cold_value, warm_value) = (
            warm_timing.get(name),
            cold_json.get(name),
            warm_json.get(name),
        ) else {
            continue;
        };
        assert!(
            !cached,
            "`{name}` is dynamic and must never be served from the cache"
        );
        // "differ or stay uncached": equal values are only acceptable because
        // the timing table already proved the collector ran live.
        if cold_value == warm_value {
            assert!(!cached);
        }
    }
}

#[test]
fn unsupported_completions_shell_exits_nonzero() {
    let sandbox = Sandbox::new("completions-unsupported");
    let output = sandbox.run(&["--completions", "tcsh"]);
    assert_failure(&output);
    assert!(
        stdout(&output).contains("Unsupported shell"),
        "{}",
        stdout(&output)
    );
    assert!(
        stderr(&output).is_empty(),
        "the message stays on stdout: {}",
        stderr(&output)
    );

    for shell in ["bash", "zsh", "fish", "powershell", "nushell", "elvish"] {
        assert_success(&sandbox.run(&["--completions", shell]));
    }
}

#[test]
fn unknown_cpu_temperature_unit_is_a_usage_error() {
    let sandbox = Sandbox::new("cpu-temp-unit");
    let bad = sandbox.run(&["--no-config", "--cpu-temp-unit", "K", "--only", "cpu"]);
    assert_failure(&bad);
    assert!(
        stderr(&bad).contains("Invalid value for --cpu-temp-unit: K"),
        "stderr was: {}",
        stderr(&bad)
    );

    for unit in ["C", "F", "off"] {
        let output = sandbox.run(&[
            "--no-config",
            "--no-cache",
            "--only",
            "cpu",
            "--cpu-temp-unit",
            unit,
        ]);
        assert_success(&output);
    }
}

#[test]
fn unknown_module_names_are_usage_errors() {
    let sandbox = Sandbox::new("unknown-modules");
    for flag in ["--modules", "--only", "--hide"] {
        let output = sandbox.run(&["--no-config", flag, "cpu,memroy"]);
        assert_failure(&output);
        let err = stderr(&output);
        assert!(err.contains("Unknown module `memroy`"), "{flag}: {err}");
        assert!(err.contains("did you mean `memory`"), "{flag}: {err}");
        assert!(err.contains("valid modules:"), "{flag}: {err}");
    }

    let valid = sandbox.run(&["--no-config", "--no-cache", "--only", "titles,colors"]);
    assert_success(&valid);
}

#[test]
fn custom_ascii_path_must_be_readable() {
    let sandbox = Sandbox::new("custom-ascii-missing");
    let missing = sandbox.root().join("does-not-exist.txt");
    let output = sandbox.run(&[
        "--no-config",
        "--custom_ascii_path",
        missing.to_str().expect("utf-8 path"),
    ]);
    assert_failure(&output);
    assert!(
        stderr(&output).contains("Invalid value for --custom_ascii_path"),
        "stderr was: {}",
        stderr(&output)
    );

    let art = sandbox.write("logo.txt", "LOGO\n");
    let ok = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--custom_ascii_path",
        art.to_str().expect("utf-8 path"),
        "--only",
        "titles",
    ]);
    assert_success(&ok);
    assert!(stdout(&ok).contains("LOGO"), "stdout was: {}", stdout(&ok));
}

#[test]
fn ascii_colors_rejects_out_of_range_indices() {
    let sandbox = Sandbox::new("ascii-colors-range");
    for bad in ["16", "1,2,99", "1,abc"] {
        let output = sandbox.run(&["--no-config", "--ascii_colors", bad]);
        assert_failure(&output);
        assert!(
            stderr(&output).contains("Invalid value for --ascii_colors"),
            "{bad}: stderr was: {}",
            stderr(&output)
        );
    }

    for good in ["1,2,3", "distro", "ubuntu"] {
        let output = sandbox.run(&[
            "--no-config",
            "--no-cache",
            "--ascii_colors",
            good,
            "--only",
            "titles",
        ]);
        assert_success(&output);
    }
}

#[test]
fn help_lists_the_documented_disk_path_override() {
    let sandbox = Sandbox::new("help-disk-path");
    let output = sandbox.run(&["--help"]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("--disk-path <list>"),
        "--disk-path is documented in README/man and accepted by the parser"
    );
}

#[test]
fn help_and_version_exit_zero() {
    let sandbox = Sandbox::new("help");
    for flag in ["--help", "--version"] {
        let output = sandbox.run(&[flag]);
        assert_success(&output);
        assert!(!stdout(&output).is_empty(), "{flag} printed nothing");
    }
}

#[test]
fn unknown_argument_is_a_usage_error() {
    let sandbox = Sandbox::new("unknown-arg");
    let output = sandbox.run(&["--not-a-flag"]);
    assert_failure(&output);
    assert!(stdout(&output).contains("Unknown argument"));
}

/// A cache directory inside the sandbox, so nothing here reads or writes the
/// developer's real cache.
fn sandbox_cache(sandbox: &Sandbox) -> (PathBuf, String) {
    let path = sandbox.root().join("collector-cache");
    std::fs::create_dir_all(&path).expect("cache dir");
    let text = path.to_str().expect("utf-8 path").to_string();
    (path, text)
}

fn cache_entry(collector: &str, created_unix: u64) -> String {
    format!(
        r#"{{"schema":1,"collector":"{collector}","variant":"","created_unix":{created_unix},"payload":"1"}}"#
    )
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after epoch")
        .as_secs()
}

#[test]
fn cache_stats_reports_an_empty_cache_then_a_populated_one() {
    let sandbox = Sandbox::new("cache-stats");
    let (cache, cache_dir) = sandbox_cache(&sandbox);

    let empty = sandbox.run(&["cache", "stats", "--cache-dir", cache_dir.as_str()]);
    assert_success(&empty);
    let text = stdout(&empty);
    assert!(
        text.contains("total: 0 entries, 0B (0 reclaimable)"),
        "{text}"
    );
    assert!(text.contains("collector"), "{text}");
    assert!(
        !text.contains('\u{1b}'),
        "cache output stays plain when piped"
    );

    // A real run populates the cache the same way a user's run does.
    assert_success(&sandbox.run(&["--no-config", "--cache-dir", cache_dir.as_str(), "--json"]));

    let populated = sandbox.run(&["cache", "stats", "--cache-dir", cache_dir.as_str()]);
    assert_success(&populated);
    let text = stdout(&populated);
    assert!(text.contains("cache dir: "), "{text}");
    assert!(text.contains("enabled: true"), "{text}");
    assert!(
        text.lines()
            .last()
            .unwrap_or_default()
            .starts_with("total: "),
        "the total must be the last line:\n{text}"
    );
    assert!(cache.exists());
}

#[test]
fn cache_stats_output_is_plain_text_and_greppable() {
    let sandbox = Sandbox::new("cache-stats-grep");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    std::fs::write(cache.join("packages.json"), cache_entry("packages", 1)).expect("write entry");

    let output = sandbox.run(&["cache", "stats", "--cache-dir", cache_dir.as_str()]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(
        !text.contains('\u{1b}'),
        "cache stats must stay plain text for scripts: {text:?}"
    );
    assert!(
        text.lines().any(|line| line.starts_with("packages")),
        "`infors cache stats | grep packages` must find a row:\n{text}"
    );
}

#[test]
fn cache_clear_refuses_without_a_target_then_honors_all() {
    let sandbox = Sandbox::new("cache-clear");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    let entry = cache.join("packages.json");
    std::fs::write(&entry, cache_entry("packages", 1)).expect("write entry");

    let refused = sandbox.run(&["cache", "clear", "--cache-dir", cache_dir.as_str()]);
    assert_failure(&refused);
    let text = stdout(&refused);
    assert!(text.contains("would remove: 1 entry"), "{text}");
    assert!(text.contains("--all"), "{text}");
    assert!(entry.exists(), "a refusal must not delete anything");

    let cleared = sandbox.run(&["cache", "clear", "--all", "--cache-dir", cache_dir.as_str()]);
    assert_success(&cleared);
    assert!(
        stdout(&cleared).contains("cleared: 1 entry"),
        "{}",
        stdout(&cleared)
    );
    assert!(!entry.exists());
}

#[test]
fn cache_prune_reclaims_expired_and_corrupt_entries() {
    let sandbox = Sandbox::new("cache-prune");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    let fresh = cache.join("packages.json");
    let expired = cache.join("wm.json");
    let corrupt = cache.join("theme.json");
    std::fs::write(&fresh, cache_entry("packages", now_unix())).expect("fresh entry");
    std::fs::write(&expired, cache_entry("wm", 1)).expect("expired entry");
    std::fs::write(&corrupt, "{ truncated").expect("corrupt entry");

    let output = sandbox.run(&["cache", "prune", "--cache-dir", cache_dir.as_str()]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("pruned: 2 entries"), "{text}");
    assert!(text.contains("kept: 1 entry"), "{text}");
    assert!(fresh.exists(), "a live entry survives pruning");
    assert!(!expired.exists());
    assert!(!corrupt.exists());
}

#[test]
fn cache_subcommand_help_and_usage_errors() {
    let sandbox = Sandbox::new("cache-help");
    let help = sandbox.run(&["cache", "--help"]);
    assert_success(&help);
    assert!(stdout(&help).contains("infors cache"));

    let unknown = sandbox.run(&["cache", "statz"]);
    assert_failure(&unknown);
    assert!(
        stdout(&unknown).contains("did you mean `stats`"),
        "{}",
        stdout(&unknown)
    );

    let (_, cache_dir) = sandbox_cache(&sandbox);
    let outside = sandbox.root().join("outside.json");
    std::fs::write(&outside, cache_entry("packages", 1)).expect("outside entry");
    let escape = sandbox.run(&[
        "cache",
        "clear",
        "--cache-dir",
        cache_dir.as_str(),
        "--collector",
        "../outside",
    ]);
    assert_failure(&escape);
    assert!(
        outside.exists(),
        "a collector name can never escape the cache dir"
    );
}

/// `--no-cache` must bypass a populated cache completely: no value is served
/// and nothing is rewritten, even right after a management command touched it.
#[test]
fn no_cache_bypasses_a_populated_cache() {
    let sandbox = Sandbox::new("cache-bypass");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    let entry = cache.join("packages.json");
    std::fs::write(
        &entry,
        r#"{"schema":1,"collector":"packages","variant":"tiny","created_unix":4102444800,"payload":"cached-from-disk"}"#,
    )
    .expect("write entry");
    let before = std::fs::read(&entry).expect("read entry");

    let timed = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--timing",
        "--modules",
        "packages",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_success(&timed);
    let table = timing_table(&stderr(&timed));
    assert_eq!(
        table.get("packages"),
        Some(&false),
        "--no-cache must never read the cache:\n{}",
        stderr(&timed)
    );

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--json",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_success(&output);
    assert!(
        !stdout(&output).contains("cached-from-disk"),
        "--no-cache leaked a cached payload into --json"
    );
    assert_eq!(
        std::fs::read(&entry).expect("read entry"),
        before,
        "--no-cache must not rewrite the entry"
    );
    let names: Vec<String> = std::fs::read_dir(&cache)
        .expect("read cache dir")
        .map(|item| {
            item.expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        vec!["packages.json".to_string()],
        "no new cache files"
    );
}

#[test]
fn network_modules_are_listed_and_collected() {
    let sandbox = Sandbox::new("network-modules");
    let listing = sandbox.run(&["--list-modules"]);
    assert_success(&listing);
    let names = stdout(&listing);
    for name in ["local_ip", "wifi", "vpn", "public_ip"] {
        assert!(
            names.lines().any(|line| line == name),
            "--list-modules omits {name}"
        );
    }

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "wifi,vpn,public_ip",
        "--json",
    ]);
    assert_success(&output);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("stdout is JSON");
    let extras = value["extras"].as_object().expect("extras object");
    for name in ["wifi", "vpn", "public_ip"] {
        assert!(extras.contains_key(name), "extras omits {name}");
    }
    assert!(
        extras["public_ip"].is_null(),
        "public_ip must stay off without --public-ip"
    );
}

#[cfg(unix)]
#[test]
fn public_ip_requires_the_explicit_flag() {
    use std::os::unix::fs::PermissionsExt;

    let sandbox = Sandbox::new("public-ip");
    let bin = sandbox.root().join("bin");
    std::fs::create_dir_all(&bin).expect("create bin dir");
    let marker = sandbox.root().join("curl-called");
    let script = format!(
        "#!/bin/sh\necho called > '{}'\nprintf '203.0.113.7\\n'\n",
        marker.display()
    );
    let curl = bin.join("curl");
    std::fs::write(&curl, script).expect("write fake curl");
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755))
        .expect("chmod fake curl");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let output = sandbox.run_with_path(
        &[
            "--no-config",
            "--no-cache",
            "--modules",
            "public_ip",
            "--json",
        ],
        Some(&path),
    );
    assert_success(&output);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("stdout is JSON");
    assert!(value["extras"]["public_ip"].is_null());
    assert!(
        !marker.exists(),
        "public_ip made an outbound request without --public-ip"
    );

    let output = sandbox.run_with_path(
        &[
            "--no-config",
            "--no-cache",
            "--modules",
            "public_ip",
            "--public-ip",
            "--json",
        ],
        Some(&path),
    );
    assert_success(&output);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("stdout is JSON");
    assert_eq!(value["extras"]["public_ip"], "203.0.113.7");
    assert!(marker.exists(), "--public-ip did not query the address");
}

#[test]
fn system_modules_report_load_processes_users_and_swap() {
    let sandbox = Sandbox::new("system-modules");
    let listing = sandbox.run(&["--list-modules"]);
    assert_success(&listing);
    let names = stdout(&listing);
    for name in ["load", "processes", "users", "swap"] {
        assert!(
            names.lines().any(|line| line == name),
            "--list-modules omits {name}"
        );
    }
    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "load,processes,users,swap",
        "--json",
    ]);
    assert_success(&output);
    let value: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("stdout is JSON");
    let extras = value["extras"].as_object().expect("extras object");

    if cfg!(windows) {
        assert!(extras["load"].is_null() || extras["load"].is_string());
    } else {
        let load = extras["load"].as_str().expect("load is a string");
        let parts: Vec<&str> = load.split_whitespace().collect();
        assert_eq!(
            parts.len(),
            3,
            "load average should have three values: {load}"
        );
        for part in parts {
            assert!(
                part.parse::<f64>().is_ok(),
                "load value is not numeric: {part}"
            );
        }
    }

    let processes = extras["processes"].as_str().expect("processes is a string");
    assert!(
        processes.parse::<u64>().is_ok_and(|count| count > 0),
        "process count should be a positive integer: {processes}"
    );

    match &extras["users"] {
        serde_json::Value::Null => {}
        serde_json::Value::String(users) => {
            assert!(
                users.contains('('),
                "users should name the sessions: {users}"
            );
        }
        other => panic!("users should be a string or null, got {other}"),
    }

    match &extras["swap"] {
        serde_json::Value::Null => {}
        serde_json::Value::String(swap) => {
            assert!(swap.contains(" / "), "swap should be used / total: {swap}");
        }
        other => panic!("swap should be a string or null, got {other}"),
    }
}

#[test]
fn desktop_extra_modules_are_listed_and_collected() {
    let sandbox = Sandbox::new("desktop-extras");
    let listing = sandbox.run(&["--list-modules"]);
    assert_success(&listing);
    let names = stdout(&listing);
    for name in ["time", "sound", "wallpaper", "editor"] {
        assert!(
            names.lines().any(|line| line == name),
            "--list-modules omits {name}"
        );
    }
}

#[test]
fn auto_theme_uses_the_terminal_palette() {
    let sandbox = Sandbox::new("auto-theme");
    let palette =
        "fg=#eeeeee;bg=#101010;4=#3366cc;6=#33cccc;5=#cc33cc;1=#cc3333;3=#cccc33;8=#666666";

    let output = sandbox.run_with_env(
        &[
            "--no-config",
            "--no-cache",
            "--modules",
            "titles",
            "--theme",
            "auto",
        ],
        &[("INFORS_TERMINAL_PALETTE", palette)],
    );
    assert_success(&output);
    let rendered = stdout(&output);
    assert!(
        rendered.contains("\u{1b}[1;38;2;51;204;204m"),
        "auto theme should use the terminal's cyan for the title: {rendered:?}"
    );
    assert!(
        rendered.contains("\u{1b}[0;38;2;238;238;238m"),
        "auto theme should use the terminal's foreground for values: {rendered:?}"
    );

    let config = sandbox.write("auto.jsonc", r#"{ "theme": "auto" }"#);
    let output = sandbox.run_with_env(
        &[
            "--config",
            &config.to_string_lossy(),
            "--no-cache",
            "--modules",
            "titles",
        ],
        &[("INFORS_TERMINAL_PALETTE", palette)],
    );
    assert_success(&output);
    assert!(
        stdout(&output).contains("\u{1b}[1;38;2;51;204;204m"),
        "config theme auto should use the terminal palette"
    );
    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "titles",
        "--theme",
        "auto",
    ]);
    assert_success(&output);
    assert!(
        stderr(&output).contains("could not detect the terminal palette"),
        "auto theme without a palette should warn: {}",
        stderr(&output)
    );
}

#[test]
fn list_themes_shows_the_auto_row() {
    let sandbox = Sandbox::new("auto-theme-list");
    let output = sandbox.run(&["--list-themes"]);
    assert_success(&output);
    let listing = strip_ansi(&stdout(&output));
    assert!(
        listing
            .lines()
            .any(|line| line.starts_with("auto") && line.contains("auto")),
        "--list-themes should show the auto row: {listing}"
    );
}

#[test]
fn structured_output_formats_render_the_layout() {
    let sandbox = Sandbox::new("formats");

    let markdown = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro,kernel",
        "--format",
        "markdown",
    ]);
    assert_success(&markdown);
    let text = stdout(&markdown);
    assert!(text.starts_with("# infors\n\n| Module | Value |"), "{text}");
    assert!(text.contains("| Distro |"), "{text}");
    assert!(text.contains("| Kernel |"), "{text}");

    let html = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro,kernel",
        "--format",
        "html",
    ]);
    assert_success(&html);
    let text = stdout(&html);
    assert!(text.starts_with("<!DOCTYPE html>"), "{text}");
    assert!(text.contains("<table>"), "{text}");
    assert!(text.contains("<td>Distro</td>"), "{text}");
    assert!(text.contains("<td>Kernel</td>"), "{text}");

    let yaml = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro,kernel",
        "--format",
        "yaml",
    ]);
    assert_success(&yaml);
    let text = stdout(&yaml);
    assert!(text.contains("Distro: "), "{text}");
    assert!(text.contains("Kernel: "), "{text}");

    let json = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro,kernel",
        "--format",
        "json",
    ]);
    assert_success(&json);
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&json)).expect("--format json emits JSON");
    assert!(value.get("distro").is_some());
    assert!(value.get("kernel").is_some());

    let bad = sandbox.run(&["--no-config", "--format", "bogus"]);
    assert_failure(&bad);
}

#[test]
fn layout_modes_arrange_the_output() {
    let sandbox = Sandbox::new("layouts");

    let columns = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--no-color",
        "--modules",
        "distro,kernel,shell,memory",
        "--layout",
        "columns",
        "--columns",
        "2",
    ]);
    assert_success(&columns);
    let text = stdout(&columns);
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(
        lines.len(),
        2,
        "four rows in two columns should be two lines: {text}"
    );
    assert!(
        lines[0].contains("distro") && lines[0].contains("shell"),
        "first column pair should hold distro and shell: {text}"
    );
    assert!(
        lines[1].contains("kernel") && lines[1].contains("memory"),
        "second column pair should hold kernel and memory: {text}"
    );

    let stacked = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--no-color",
        "--modules",
        "distro,kernel",
        "--ascii_distro",
        "arch",
        "--layout",
        "stacked",
    ]);
    assert_success(&stacked);
    let text = stdout(&stacked);
    assert!(
        text.lines()
            .any(|line| line.trim_start().starts_with("distro")),
        "stacked layout should put the info column on its own lines: {text}"
    );

    let side_by_side = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--no-color",
        "--modules",
        "distro,kernel",
        "--ascii_distro",
        "arch",
        "--layout",
        "side-by-side",
    ]);
    assert_success(&side_by_side);
    let text = stdout(&side_by_side);
    assert!(
        text.lines()
            .any(|line| !line.trim_start().starts_with("distro") && line.contains("distro")),
        "side-by-side layout should put the info beside the logo: {text}"
    );

    let bad_layout = sandbox.run(&["--no-config", "--layout", "bogus"]);
    assert_failure(&bad_layout);
    let bad_columns = sandbox.run(&["--no-config", "--columns", "many"]);
    assert_failure(&bad_columns);
}

const TINY_PNG: &[u8] = &[
    137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 0, 2, 0, 0, 0, 2, 8, 6, 0,
    0, 0, 114, 182, 13, 36, 0, 0, 0, 19, 73, 68, 65, 84, 120, 156, 99, 248, 207, 192, 240, 31, 12,
    25, 24, 254, 131, 1, 0, 73, 200, 9, 247, 20, 99, 50, 157, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66,
    96, 130,
];

fn tiny_ppm() -> Vec<u8> {
    let mut ppm = b"P6\n2 2\n255\n".to_vec();
    ppm.extend_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
    ppm
}

#[test]
fn image_logos_render_through_kitty_and_sixel() {
    let sandbox = Sandbox::new("image-logos");
    let png = sandbox.root().join("logo.png");
    std::fs::write(&png, TINY_PNG).expect("write PNG fixture");
    let ppm = sandbox.root().join("logo.ppm");
    std::fs::write(&ppm, tiny_ppm()).expect("write PPM fixture");
    let png = png.to_string_lossy().into_owned();
    let ppm = ppm.to_string_lossy().into_owned();
    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro",
        "--logo-image",
        &png,
        "--logo-protocol",
        "kitty",
    ]);
    assert_success(&output);
    let rendered = stdout(&output);
    assert!(
        rendered.contains("\x1b_Ga=T,f=100"),
        "kitty protocol was not emitted: {rendered:?}"
    );
    assert!(
        rendered.contains("\x1b\\"),
        "kitty sequence is unterminated"
    );
    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro",
        "--logo-image",
        &ppm,
        "--logo-protocol",
        "sixel",
    ]);
    assert_success(&output);
    let rendered = stdout(&output);
    assert!(
        rendered.contains("\x1bPq"),
        "sixel protocol was not emitted: {rendered:?}"
    );
    assert!(
        rendered.contains("\x1b\\"),
        "sixel sequence is unterminated"
    );

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro",
        "--logo-image",
        &png,
        "--logo-protocol",
        "ascii",
    ]);
    assert_success(&output);
    let rendered = stdout(&output);
    assert!(
        !rendered.contains("\x1b_G"),
        "ascii mode emitted kitty graphics"
    );
    assert!(!rendered.contains("\x1bPq"), "ascii mode emitted sixel");

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--modules",
        "distro",
        "--logo-image",
        &png,
    ]);
    assert_success(&output);
    let rendered = stdout(&output);
    assert!(
        !rendered.contains("\x1b_G") && !rendered.contains("\x1bPq"),
        "auto mode in a pipe must fall back to ASCII"
    );
}

#[test]
fn image_logo_errors_are_usage_errors() {
    let sandbox = Sandbox::new("image-logo-errors");
    let png = sandbox.root().join("logo.png");
    std::fs::write(&png, TINY_PNG).expect("write PNG fixture");
    let png = png.to_string_lossy().into_owned();

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--logo-image",
        "/nonexistent/infors-logo.png",
    ]);
    assert_failure(&output);

    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--logo-image",
        &png,
        "--logo-protocol",
        "bogus",
    ]);
    assert_failure(&output);

    let bad = sandbox.root().join("bad.png");
    std::fs::write(&bad, b"not an image").expect("write bad fixture");
    let bad = bad.to_string_lossy().into_owned();
    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--logo-image",
        &bad,
        "--logo-protocol",
        "sixel",
    ]);
    assert_failure(&output);
}

#[test]
fn config_show_json_is_parseable_and_has_no_comment() {
    let sandbox = Sandbox::new("config-show-json");
    let fixture = sandbox.write("show.jsonc", r#"{ flags: { memory_unit: "gib" } }"#);
    let path = fixture.to_str().expect("utf-8 path");
    for args in [
        vec!["config", "show", "--json", "--config", path],
        vec!["--json", "config", "show", "--config", path],
        vec!["config", "show", "--format", "json", "--config", path],
    ] {
        let output = sandbox.run(&args);
        assert_success(&output);
        let body = stdout(&output);
        assert!(!body.contains("Effective infors configuration"), "{body}");
        let parsed: serde_json::Value = serde_json::from_str(&body).expect("valid JSON");
        assert_eq!(parsed["flags"]["memory_unit"], "gib");
        assert!(parsed["modules"].is_array());
    }
}

#[test]
fn config_path_json_reports_the_path_and_shell_line() {
    let sandbox = Sandbox::new("config-path-json");
    let custom = sandbox.root().join("custom.jsonc");
    let path = custom.to_str().expect("utf-8 path");

    let output = sandbox.run(&["config", "path", "--json", "--config", path]);
    assert_success(&output);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(parsed["path"].as_str(), Some(path));
    assert!(parsed.get("shell").is_none());

    let shell = sandbox.run(&["config", "path", "--shell", "--json", "--config", path]);
    assert_success(&shell);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&shell)).expect("valid JSON");
    assert!(
        parsed["shell"]
            .as_str()
            .expect("shell line")
            .starts_with("export XDG_CONFIG_HOME="),
        "{parsed}"
    );
}

#[test]
fn config_check_json_reports_ok_warnings_and_failures() {
    let sandbox = Sandbox::new("config-check-json");
    let valid = sandbox.write(
        "valid.jsonc",
        r#"{ flags: { memory_unit: "gib" }, modules: [ { type: "cpu" } ] }"#,
    );
    let ok = sandbox.run(&[
        "config",
        "check",
        "--json",
        "--config",
        valid.to_str().unwrap(),
    ]);
    assert_success(&ok);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&ok)).expect("valid JSON");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["path"].as_str(), valid.to_str());
    assert!(parsed["flags"].as_u64().expect("flags") > 0);
    assert_eq!(parsed["modules"], 1);
    assert_eq!(parsed["warnings"].as_array().expect("warnings").len(), 0);
    assert!(stderr(&ok).is_empty());

    let warnings = sandbox.write("warnings.jsonc", "{\n  \"bogus_root\": true\n}\n");
    let warned = sandbox.run(&[
        "config",
        "check",
        "--json",
        "--config",
        warnings.to_str().unwrap(),
    ]);
    assert_success(&warned);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&warned)).expect("valid JSON");
    assert_eq!(parsed["ok"], true);
    let list = parsed["warnings"].as_array().expect("warnings");
    assert_eq!(list.len(), 1);
    assert!(
        list[0]["message"]
            .as_str()
            .expect("message")
            .contains("bogus_root")
    );
    assert!(stderr(&warned).is_empty());

    let broken = sandbox.write(
        "broken.jsonc",
        "{\n  \"flags\": {\n    \"cpu_brand\": 1\n  }\n}\n",
    );
    let failed = sandbox.run(&[
        "config",
        "check",
        "--json",
        "--config",
        broken.to_str().unwrap(),
    ]);
    assert_failure(&failed);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&failed)).expect("valid JSON");
    assert_eq!(parsed["ok"], false);
    assert_eq!(parsed["line"], 3);
    assert_eq!(parsed["column"], 18);
    assert_eq!(parsed["key"], "flags.cpu_brand");
    assert!(parsed["error"].as_str().expect("error").contains("bool"));
    assert!(parsed["hint"].as_str().expect("hint").contains("true"));
    assert!(stderr(&failed).is_empty());

    let missing = sandbox.root().join("missing.jsonc");
    let absent = sandbox.run(&[
        "config",
        "check",
        "--json",
        "--config",
        missing.to_str().unwrap(),
    ]);
    assert_failure(&absent);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&absent)).expect("valid JSON");
    assert_eq!(parsed["ok"], false);
    assert!(
        parsed["error"]
            .as_str()
            .expect("error")
            .contains("No config file")
    );
}

#[cfg(unix)]
#[test]
fn config_init_json_reports_created_then_existing() {
    let sandbox = Sandbox::new("config-init-json");
    let first = sandbox.run(&["config", "init", "--json"]);
    assert_success(&first);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&first)).expect("valid JSON");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["created"], true);
    let path = PathBuf::from(parsed["path"].as_str().expect("path"));
    assert!(path.exists());

    let second = sandbox.run(&["config", "init", "--json"]);
    assert_success(&second);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&second)).expect("valid JSON");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["created"], false);
}

#[test]
fn config_edit_json_without_an_editor_is_a_json_error() {
    let sandbox = Sandbox::new("config-edit-json");
    let output = sandbox.run(&["config", "edit", "--json"]);
    assert_failure(&output);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(parsed["ok"], false);
    assert!(
        parsed["error"]
            .as_str()
            .expect("error")
            .contains("No editor")
    );
    assert!(
        parsed["hint"]
            .as_str()
            .expect("hint")
            .contains("Edit this file directly")
    );
}

#[test]
fn cache_stats_json_reports_collectors_and_totals() {
    let sandbox = Sandbox::new("cache-stats-json");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    let empty = sandbox.run(&[
        "cache",
        "stats",
        "--json",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_success(&empty);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&empty)).expect("valid JSON");
    assert_eq!(parsed["dir"].as_str(), Some(cache_dir.as_str()));
    assert_eq!(parsed["exists"], true);
    assert_eq!(parsed["total_entries"], 0);
    assert_eq!(parsed["total_bytes"], 0);
    assert!(parsed["collectors"].as_array().expect("collectors").len() >= 4);

    std::fs::write(
        cache.join("packages.json"),
        cache_entry("packages", now_unix()),
    )
    .expect("write entry");
    let populated = sandbox.run(&[
        "cache",
        "stats",
        "--json",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_success(&populated);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&populated)).expect("valid JSON");
    assert_eq!(parsed["total_entries"], 1);
    let packages = parsed["collectors"]
        .as_array()
        .expect("collectors")
        .iter()
        .find(|row| row["collector"] == "packages")
        .expect("packages row");
    assert_eq!(packages["entries"], 1);
    assert_eq!(packages["state"], "live");
    assert!(packages["ttl"].as_u64().expect("ttl") > 0);
}

#[test]
fn cache_clear_json_reports_refusal_and_removal() {
    let sandbox = Sandbox::new("cache-clear-json");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    std::fs::write(
        cache.join("packages.json"),
        cache_entry("packages", now_unix()),
    )
    .expect("write entry");

    let refused = sandbox.run(&[
        "cache",
        "clear",
        "--json",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_failure(&refused);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&refused)).expect("valid JSON");
    assert_eq!(parsed["deleted"], false);
    assert_eq!(parsed["would_remove_entries"], 1);
    assert!(
        parsed["error"]
            .as_str()
            .expect("error")
            .contains("Nothing was deleted")
    );

    let unknown = sandbox.run(&[
        "cache",
        "clear",
        "--json",
        "--collector",
        "bogus",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_failure(&unknown);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&unknown)).expect("valid JSON");
    assert_eq!(parsed["deleted"], false);
    assert!(
        parsed["error"]
            .as_str()
            .expect("error")
            .contains("Unknown collector")
    );
    assert!(
        parsed["cached_collectors"]
            .as_array()
            .expect("collectors")
            .iter()
            .any(|value| value == "packages")
    );

    let cleared = sandbox.run(&[
        "cache",
        "clear",
        "--json",
        "--all",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_success(&cleared);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&cleared)).expect("valid JSON");
    assert_eq!(parsed["deleted"], true);
    assert_eq!(parsed["removed"], 1);
    assert_eq!(parsed["failed"], 0);
    assert_eq!(parsed["collectors"][0], "packages");
    assert!(!cache.join("packages.json").exists());
}

#[test]
fn cache_prune_json_reports_reclaimed_states() {
    let sandbox = Sandbox::new("cache-prune-json");
    let (cache, cache_dir) = sandbox_cache(&sandbox);
    std::fs::write(cache.join("packages.json"), cache_entry("packages", 1)).expect("expired entry");
    std::fs::write(cache.join("theme.json"), cache_entry("theme", now_unix())).expect("live entry");

    let output = sandbox.run(&[
        "cache",
        "prune",
        "--json",
        "--cache-dir",
        cache_dir.as_str(),
    ]);
    assert_success(&output);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
    assert_eq!(parsed["removed"], 1);
    assert_eq!(parsed["kept"], 1);
    assert_eq!(parsed["failed"], 0);
    assert_eq!(parsed["removed_by_state"]["expired"], 1);
    assert!(!cache.join("packages.json").exists());
    assert!(cache.join("theme.json").exists());
}

#[test]
fn list_themes_json_reports_sources_and_palettes() {
    let sandbox = Sandbox::new("list-themes-json");
    for args in [
        vec!["--list-themes", "--json"],
        vec!["--json", "--list-themes"],
        vec!["--list-themes", "--format", "json"],
    ] {
        let output = sandbox.run(&args);
        assert_success(&output);
        let body = stdout(&output);
        assert!(
            !body.contains('\u{1b}'),
            "JSON must not contain ANSI escapes"
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).expect("valid JSON");
        let themes = parsed["themes"].as_array().expect("themes");
        assert_eq!(themes[0]["name"], "auto");
        assert_eq!(themes[0]["source"], "auto");
        assert!(themes[0]["palette"].is_null());
        let nord = themes
            .iter()
            .find(|theme| theme["name"] == "nord")
            .expect("nord");
        assert_eq!(nord["source"], "bundled");
        assert!(nord["palette"]["title"].is_string());
    }
}

#[test]
fn list_modules_json_matches_the_plain_listing() {
    let sandbox = Sandbox::new("list-modules-json");
    let plain = sandbox.run(&["--list-modules"]);
    assert_success(&plain);
    let names: Vec<String> = stdout(&plain).lines().map(str::to_string).collect();
    for args in [
        vec!["--list-modules", "--json"],
        vec!["--json", "--list-modules"],
        vec!["--list-modules", "--format", "json"],
    ] {
        let output = sandbox.run(&args);
        assert_success(&output);
        let parsed: serde_json::Value = serde_json::from_str(&stdout(&output)).expect("valid JSON");
        let modules: Vec<String> = parsed["modules"]
            .as_array()
            .expect("modules")
            .iter()
            .map(|value| value.as_str().expect("name").to_string())
            .collect();
        assert_eq!(modules, names);
    }
}

#[test]
fn list_options_json_covers_the_reference_and_text_stays_readable() {
    let sandbox = Sandbox::new("list-options-json");
    let text = sandbox.run(&["--list-options"]);
    assert_success(&text);
    let body = stdout(&text);
    for needle in [
        "layout_mode",
        "columns",
        "public_ip",
        "ttl_seconds.wsl",
        "\"image\"",
        "protocol",
    ] {
        assert!(
            body.contains(needle),
            "--list-options misses {needle}:\n{body}"
        );
    }
    assert!(
        !body.contains("keyColor"),
        "keyColor is not a supported module key:\n{body}"
    );

    for args in [
        vec!["--list-options", "--json"],
        vec!["--json", "--list-options"],
        vec!["--list-options", "--format", "json"],
    ] {
        let output = sandbox.run(&args);
        assert_success(&output);
        let json = stdout(&output);
        assert!(
            !json.contains('\u{1b}'),
            "JSON must not contain ANSI escapes"
        );
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        let sections = parsed["sections"].as_array().expect("sections");
        let names: Vec<&str> = sections
            .iter()
            .map(|section| section["name"].as_str().expect("name"))
            .collect();
        assert_eq!(names, ["flags", "cache", "logo", "modules"]);
        let keys: Vec<&str> = sections
            .iter()
            .flat_map(|section| section["options"].as_array().expect("options"))
            .map(|option| option["key"].as_str().expect("key"))
            .collect();
        for needle in [
            "layout_mode",
            "columns",
            "public_ip",
            "ttl_seconds.wsl",
            "protocol",
            "padding.top",
            "label",
            "field",
            "text",
        ] {
            assert!(keys.contains(&needle), "JSON reference misses {needle}");
        }
        assert!(!json.contains("keyColor"));
    }
}

#[test]
fn config_check_fails_on_a_logo_problem_that_aborts_a_run() {
    let sandbox = Sandbox::new("config-check-logo");
    let fixture = sandbox.write("image.jsonc", r#"{ "logo": { "type": "image" } }"#);
    let path = fixture.to_str().expect("utf-8 path");

    let output = sandbox.run(&["config", "check", "--config", path]);
    assert_failure(&output);
    let err = stderr(&output);
    assert!(
        err.contains("Config has 1 problem(s)"),
        "the problem count is missing:\n{err}"
    );
    assert!(
        err.contains("logo.source") && err.contains("empty"),
        "the problem must name logo.source:\n{err}"
    );
    assert!(
        !stdout(&output).contains("Config OK"),
        "a config a run would abort on must not be reported OK:\n{}",
        stdout(&output)
    );

    let json = sandbox.run(&["config", "check", "--json", "--config", path]);
    assert_failure(&json);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&json)).expect("valid JSON");
    assert_eq!(parsed["ok"], false);
    let problems = parsed["problems"].as_array().expect("problems");
    assert_eq!(problems.len(), 1, "{parsed}");
    assert!(
        problems[0]
            .as_str()
            .expect("problem")
            .contains("logo.source")
    );
    assert_eq!(parsed["warnings"].as_array().expect("warnings").len(), 0);
}

#[test]
fn config_check_fails_on_an_unknown_logo_protocol() {
    let sandbox = Sandbox::new("config-check-protocol");
    let fixture = sandbox.write(
        "protocol.jsonc",
        r#"{ "logo": { "type": "image", "source": "logo.png", "protocol": "wat" } }"#,
    );
    let path = fixture.to_str().expect("utf-8 path");

    let output = sandbox.run(&["config", "check", "--config", path]);
    assert_failure(&output);
    let err = stderr(&output);
    assert!(err.contains("logo.protocol"), "{err}");
    assert!(err.contains("wat"), "{err}");

    let valid = sandbox.write(
        "valid.jsonc",
        r#"{ "logo": { "type": "image", "source": "logo.png", "protocol": "kitty" } }"#,
    );
    let ok = sandbox.run(&["config", "check", "--config", valid.to_str().unwrap()]);
    assert_success(&ok);
    assert!(
        stdout(&ok).contains("Config OK"),
        "a valid image logo must check clean:\n{}",
        stdout(&ok)
    );
    assert!(stderr(&ok).is_empty(), "stderr was: {}", stderr(&ok));
}

#[test]
fn config_check_warns_about_a_column_count_above_eight() {
    let sandbox = Sandbox::new("config-check-columns");
    let fixture = sandbox.write("columns.jsonc", r#"{ "flags": { "columns": 9 } }"#);
    let path = fixture.to_str().expect("utf-8 path");

    let output = sandbox.run(&["config", "check", "--config", path]);
    assert_success(&output);
    assert!(
        stdout(&output).contains("Config OK with 1 warning(s)"),
        "columns above 8 should be one warning:\n{}",
        stdout(&output)
    );
    let err = stderr(&output);
    assert!(err.contains("columns"), "{err}");
    assert!(err.contains("9"), "{err}");

    let json = sandbox.run(&["config", "check", "--json", "--config", path]);
    assert_success(&json);
    let parsed: serde_json::Value = serde_json::from_str(&stdout(&json)).expect("valid JSON");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["warnings"].as_array().expect("warnings").len(), 1);
    assert_eq!(parsed["problems"].as_array().expect("problems").len(), 0);
}

#[test]
fn modules_cli_accepts_break_as_a_spacer() {
    let sandbox = Sandbox::new("modules-break");
    let output = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--no-color",
        "--modules",
        "distro,break,kernel",
        "--ascii_distro",
        "arch",
        "--layout",
        "stacked",
    ]);
    assert_success(&output);
    let text = stdout(&output);
    let lines: Vec<&str> = text.lines().collect();
    let distro = lines
        .iter()
        .position(|line| line.contains("distro"))
        .unwrap_or_else(|| panic!("distro row missing:\n{text}"));
    let kernel = lines
        .iter()
        .position(|line| line.contains("kernel"))
        .unwrap_or_else(|| panic!("kernel row missing:\n{text}"));
    assert!(distro < kernel, "distro should come before kernel:\n{text}");
    assert!(
        lines[distro + 1..kernel]
            .iter()
            .any(|line| line.trim().is_empty()),
        "`break` should leave a blank line between the rows:\n{text}"
    );

    let alone = sandbox.run(&[
        "--no-config",
        "--no-cache",
        "--no-color",
        "--modules",
        "break",
        "--ascii_distro",
        "arch",
    ]);
    assert_success(&alone);

    for flag in ["--only", "--hide"] {
        let rejected = sandbox.run(&["--no-config", flag, "break"]);
        assert_failure(&rejected);
        assert!(
            stderr(&rejected).contains("Unknown module `break`"),
            "{flag} should still reject break:\n{}",
            stderr(&rejected)
        );
    }
}
