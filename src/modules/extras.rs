//! Small, self-contained system facts.
//!
//! Each entry in [`EXTRA_MODULES`] is a tiny read-only collector that can be
//! referenced from the `modules` array in `config.jsonc` by its `name`.
//! Keeping them here avoids duplicating a whole platform module tree for a
//! single value.

use std::time::Duration;

use crate::modules::cmd;

/// A pluggable one-line information module.
pub struct ExtraModule {
    /// Name used in the config layout (`{ "type": "local_ip" }`).
    pub name: &'static str,
    /// Default label shown when the config entry has no `key`.
    pub label: &'static str,
    /// Collector returning the rendered value, or `None` when unavailable.
    pub collect: fn() -> Option<String>,
}

/// Every extra module, in the order shown by `--list-modules`.
pub static EXTRA_MODULES: &[ExtraModule] = &[
    ExtraModule {
        name: "swap",
        label: "Swap",
        collect: swap,
    },
    ExtraModule {
        name: "icons",
        label: "Icons",
        collect: icons,
    },
    ExtraModule {
        name: "cursor",
        label: "Cursor",
        collect: cursor,
    },
    ExtraModule {
        name: "wm_theme",
        label: "WM Theme",
        collect: wm_theme,
    },
    ExtraModule {
        name: "local_ip",
        label: "Local IP",
        collect: local_ip,
    },
    ExtraModule {
        name: "wifi",
        label: "WiFi",
        collect: wifi,
    },
    ExtraModule {
        name: "vpn",
        label: "VPN",
        collect: vpn,
    },
    ExtraModule {
        name: "public_ip",
        label: "Public IP",
        collect: public_ip,
    },
    ExtraModule {
        name: "terminal",
        label: "Terminal",
        collect: terminal,
    },
    ExtraModule {
        name: "locale",
        label: "Locale",
        collect: locale,
    },
    ExtraModule {
        name: "timezone",
        label: "Timezone",
        collect: timezone,
    },
    ExtraModule {
        name: "time",
        label: "Time",
        collect: time,
    },
    ExtraModule {
        name: "board",
        label: "Board",
        collect: board,
    },
    ExtraModule {
        name: "bios",
        label: "BIOS",
        collect: bios,
    },
    ExtraModule {
        name: "boot_mode",
        label: "Boot",
        collect: boot_mode,
    },
    ExtraModule {
        name: "virtualization",
        label: "Virtualization",
        collect: virtualization,
    },
    ExtraModule {
        name: "gpu_driver",
        label: "GPU Driver",
        collect: gpu_driver,
    },
    ExtraModule {
        name: "battery_time",
        label: "Battery Time",
        collect: battery_time,
    },
    ExtraModule {
        name: "dark_mode",
        label: "Color Scheme",
        collect: dark_mode,
    },
    ExtraModule {
        name: "load",
        label: "Load",
        collect: load_average,
    },
    ExtraModule {
        name: "processes",
        label: "Processes",
        collect: processes,
    },
    ExtraModule {
        name: "users",
        label: "Users",
        collect: users,
    },
    ExtraModule {
        name: "init",
        label: "Init",
        collect: init,
    },
    ExtraModule {
        name: "display_server",
        label: "Display",
        collect: display_server,
    },
    #[cfg(target_os = "linux")]
    ExtraModule {
        name: "wsl",
        label: "WSL",
        collect: wsl,
    },
    ExtraModule {
        name: "font",
        label: "Font",
        collect: font,
    },
    ExtraModule {
        name: "sound",
        label: "Sound",
        collect: sound,
    },
    ExtraModule {
        name: "wallpaper",
        label: "Wallpaper",
        collect: wallpaper,
    },
    ExtraModule {
        name: "editor",
        label: "Editor",
        collect: editor,
    },
];

/// Extra modules slow enough to be worth caching. Their collector name doubles
/// as the cache key in `crate::cache::CACHEABLE`.
pub static CACHED_EXTRAS: &[&str] = &["wsl"];

/// Looks up an extra module by config name.
pub fn find(name: &str) -> Option<&'static ExtraModule> {
    EXTRA_MODULES.iter().find(|module| module.name == name)
}

/// Windows build behind WSL, e.g. `Windows 11 build 22631 (WSL 2)`.
///
/// Reports nothing outside WSL, so the row is skipped when piped into a layout
/// on a bare-metal Linux host.
#[cfg(target_os = "linux")]
fn wsl() -> Option<String> {
    let info = crate::modules::linux::system::wsl::detect()?;
    Some(info.summary())
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn read_trimmed(path: &str) -> Option<String> {
    let value = std::fs::read_to_string(path).ok()?;
    let value = value.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}

fn command(program: &str, args: &[&str]) -> Option<String> {
    cmd::run(program, args, Duration::from_millis(1000))
}

fn gsettings(schema: &str, key: &str) -> Option<String> {
    let value = command("gsettings", &["get", schema, key])?;
    let value = value.trim().trim_matches('\'').to_string();
    if value.is_empty() || value == "@as []" {
        None
    } else {
        Some(value)
    }
}

fn xfconf(channel: &str, property: &str) -> Option<String> {
    command("xfconf-query", &["-c", channel, "-p", property])
}

/// Formats a byte count using binary units.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

// ---------------------------------------------------------------------------
// Collectors
// ---------------------------------------------------------------------------

/// Used/total swap from `/proc/meminfo` or `sysctl vm.swapusage`.
fn swap() -> Option<String> {
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        let mut total_kb = 0u64;
        let mut free_kb = 0u64;

        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("SwapTotal:") {
                total_kb = rest.split_whitespace().next()?.parse().ok()?;
            } else if let Some(rest) = line.strip_prefix("SwapFree:") {
                free_kb = rest.split_whitespace().next()?.parse().ok()?;
            }
        }

        if total_kb > 0 {
            let used_kb = total_kb.saturating_sub(free_kb);
            return Some(format!(
                "{} / {}",
                human_size(used_kb * 1024),
                human_size(total_kb * 1024)
            ));
        }
    }

    if cfg!(any(target_os = "macos", target_os = "freebsd"))
        && let Some(output) = command("sysctl", &["-n", "vm.swapusage"])
    {
        let total = parse_swap_field(&output, "total =")?;
        let used = parse_swap_field(&output, "used =")?;
        return Some(format!("{} / {}", human_size(used), human_size(total)));
    }

    None
}

fn parse_swap_field(output: &str, key: &str) -> Option<u64> {
    let rest = output.split_once(key)?.1.trim_start();
    let mut parts = rest.split_whitespace();
    let token = parts.next()?;
    let split = token
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(token.len());
    let (number, suffix) = token.split_at(split);
    let value: f64 = number.parse().ok()?;
    let unit = if suffix.is_empty() {
        parts.next()?.chars().next()?
    } else {
        suffix.chars().next()?
    };
    let unit = unit.to_ascii_uppercase();
    let multiplier = match unit {
        'B' => 1.0,
        'K' => 1024.0,
        'M' => 1024.0 * 1024.0,
        'G' => 1024.0 * 1024.0 * 1024.0,
        'T' => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((value * multiplier) as u64)
}

/// Icon theme (GNOME/Xfce settings).
fn icons() -> Option<String> {
    gsettings("org.gnome.desktop.interface", "icon-theme")
        .or_else(|| xfconf("xsettings", "/Net/IconThemeName"))
}

/// Cursor theme (GNOME/Xfce settings).
fn cursor() -> Option<String> {
    gsettings("org.gnome.desktop.interface", "cursor-theme")
        .or_else(|| xfconf("xsettings", "/Gtk/CursorThemeName"))
}

/// Window manager theme.
fn wm_theme() -> Option<String> {
    gsettings("org.gnome.desktop.wm.preferences", "theme")
        .or_else(|| xfconf("xsettings", "/Net/ThemeName"))
}

/// Primary local IPv4 address.
fn local_ip() -> Option<String> {
    if let Some(route) = command("ip", &["route", "get", "1.1.1.1"]) {
        let tokens: Vec<&str> = route.split_whitespace().collect();
        if let Some(index) = tokens.iter().position(|token| *token == "src")
            && let Some(address) = tokens.get(index + 1)
        {
            return Some((*address).to_string());
        }
    }

    if let Some(addresses) = command("hostname", &["-I"])
        && let Some(first) = addresses.split_whitespace().next()
    {
        return Some(first.to_string());
    }

    if cfg!(windows) {
        let output = command("ipconfig", &[])?;
        for line in output.lines() {
            if let Some(position) = line.find("IPv4")
                && let Some(address) = line[position..].split(':').nth(1)
            {
                let address = address.trim();
                if !address.is_empty() {
                    return Some(address.to_string());
                }
            }
        }
    }

    None
}

/// Active Wi-Fi network name (SSID).
fn wifi() -> Option<String> {
    if cfg!(target_os = "linux") {
        if let Some(ssid) = command("iwgetid", &["-r"]) {
            return Some(ssid);
        }
        if let Some(output) = command("nmcli", &["-t", "-f", "active,ssid", "dev", "wifi"])
            && let Some(ssid) = parse_nmcli_wifi(&output)
        {
            return Some(ssid);
        }
        if let Some(output) = command("iw", &["dev"]) {
            for interface in parse_iw_dev(&output) {
                if let Some(link) = command("iw", &["dev", &interface, "link"])
                    && let Some(ssid) = parse_iw_link(&link)
                {
                    return Some(ssid);
                }
            }
        }
        if let Some(output) = command("iwconfig", &[])
            && let Some(ssid) = parse_iwconfig(&output)
        {
            return Some(ssid);
        }
    }

    if cfg!(target_os = "macos") {
        if let Some(output) = command("networksetup", &["-getairportnetwork", "en0"])
            && let Some(ssid) = parse_networksetup(&output)
        {
            return Some(ssid);
        }
        if let Some(output) = command(
            "/System/Library/PrivateFrameworks/Apple80211.framework/Versions/Current/Resources/airport",
            &["-I"],
        ) && let Some(ssid) = parse_airport(&output)
        {
            return Some(ssid);
        }
    }

    if cfg!(windows)
        && let Some(output) = command("netsh", &["wlan", "show", "interfaces"])
        && let Some(ssid) = parse_netsh_wlan(&output)
    {
        return Some(ssid);
    }

    if cfg!(target_os = "freebsd")
        && let Some(output) = command("ifconfig", &[])
        && let Some(ssid) = parse_ifconfig_ssid(&output)
    {
        return Some(ssid);
    }

    None
}

fn parse_nmcli_wifi(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let (active, ssid) = line.split_once(':')?;
        if !active.trim().eq_ignore_ascii_case("yes") {
            return None;
        }
        let ssid = ssid.trim();
        if ssid.is_empty() || ssid == "--" {
            None
        } else {
            Some(ssid.to_string())
        }
    })
}

fn parse_iw_dev(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.trim().strip_prefix("Interface "))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

fn parse_iw_link(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let ssid = line.trim().strip_prefix("SSID:")?.trim();
        if ssid.is_empty() {
            None
        } else {
            Some(ssid.to_string())
        }
    })
}

fn parse_iwconfig(output: &str) -> Option<String> {
    for line in output.lines() {
        let Some(start) = line.find("ESSID:\"") else {
            continue;
        };
        let rest = &line[start + "ESSID:\"".len()..];
        let Some(end) = rest.find('"') else {
            continue;
        };
        let ssid = &rest[..end];
        if !ssid.is_empty() && ssid != "off/any" {
            return Some(ssid.to_string());
        }
    }
    None
}

fn parse_networksetup(output: &str) -> Option<String> {
    let line = output
        .lines()
        .find(|line| line.trim_start().starts_with("Current Wi-Fi Network:"))?;
    let ssid = line.split_once(':')?.1.trim();
    if ssid.is_empty() || ssid.to_ascii_lowercase().contains("not associated") {
        None
    } else {
        Some(ssid.to_string())
    }
}

fn parse_airport(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let ssid = line.trim().strip_prefix("SSID:")?.trim();
        if ssid.is_empty() {
            None
        } else {
            Some(ssid.to_string())
        }
    })
}

fn parse_netsh_wlan(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        if key.trim().eq_ignore_ascii_case("SSID") {
            let ssid = value.trim();
            if ssid.is_empty() {
                None
            } else {
                Some(ssid.to_string())
            }
        } else {
            None
        }
    })
}

fn parse_ifconfig_ssid(output: &str) -> Option<String> {
    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if let Some(index) = tokens.iter().position(|token| *token == "ssid")
            && let Some(ssid) = tokens.get(index + 1)
            && !ssid.is_empty()
        {
            return Some((*ssid).trim_matches('"').to_string());
        }
    }
    None
}

/// Active VPN tunnel, if one is up.
fn vpn() -> Option<String> {
    let mut found: Vec<String> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Ok(entries) = std::fs::read_dir("/sys/class/net") {
            let mut names: Vec<String> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            for name in names {
                if let Some(kind) = vpn_kind(&name)
                    && interface_is_up(&name)
                {
                    found.push(format!("{kind} ({name})"));
                }
            }
        }
        if let Some(output) = command(
            "nmcli",
            &["-t", "-f", "TYPE,NAME", "connection", "show", "--active"],
        ) {
            for (kind, name) in parse_nmcli_vpn(&output) {
                if !found
                    .iter()
                    .any(|entry| entry.ends_with(&format!("({name})")))
                {
                    found.push(format!("{kind} ({name})"));
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(output) = command("scutil", &["--nc", "list"]) {
            for name in parse_scutil_vpn(&output) {
                found.push(format!("VPN ({name})"));
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(output) = command("netsh", &["interface", "show", "interface"]) {
            for name in parse_netsh_vpn(&output) {
                found.push(format!("VPN ({name})"));
            }
        }
    }

    #[cfg(target_os = "freebsd")]
    {
        if let Some(output) = command("ifconfig", &["-l"]) {
            for name in output.split_whitespace() {
                if let Some(kind) = vpn_kind(name) {
                    found.push(format!("{kind} ({name})"));
                }
            }
        }
    }

    if found.is_empty() {
        None
    } else {
        Some(found.join(", "))
    }
}

#[cfg_attr(not(any(target_os = "linux", target_os = "freebsd")), allow(dead_code))]
fn vpn_kind(interface: &str) -> Option<&'static str> {
    const IGNORED: &[&str] = &[
        "tunl0", "sit0", "ip6tnl0", "gre0", "gretap0", "erspan0", "ip_vti0", "ip6_vti0",
    ];
    if IGNORED.contains(&interface) {
        return None;
    }
    if interface.starts_with("wg") {
        Some("WireGuard")
    } else if interface.starts_with("tailscale") {
        Some("Tailscale")
    } else if interface.starts_with("zt") {
        Some("ZeroTier")
    } else if interface.starts_with("nordlynx") {
        Some("NordVPN")
    } else if interface.starts_with("proton") {
        Some("ProtonVPN")
    } else if interface.starts_with("mullvad") {
        Some("Mullvad")
    } else if interface.starts_with("ipsec") {
        Some("IPsec")
    } else if interface.starts_with("ppp") {
        Some("PPP")
    } else if interface.starts_with("tun") || interface.starts_with("tap") {
        Some("OpenVPN")
    } else if interface.starts_with("utun") || interface.starts_with("vpn") {
        Some("VPN")
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn interface_is_up(interface: &str) -> bool {
    let flags = std::fs::read_to_string(format!("/sys/class/net/{interface}/flags"))
        .ok()
        .and_then(|value| u32::from_str_radix(value.trim(), 16).ok());
    match flags {
        Some(flags) => flags & 0x1 != 0,
        None => false,
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn parse_nmcli_vpn(output: &str) -> Vec<(&'static str, String)> {
    output
        .lines()
        .filter_map(|line| {
            let (kind, name) = line.split_once(':')?;
            let kind = match kind.trim().to_ascii_lowercase().as_str() {
                "vpn" => "VPN",
                "wireguard" => "WireGuard",
                "tun" => "OpenVPN",
                _ => return None,
            };
            let name = name.trim();
            if name.is_empty() {
                None
            } else {
                Some((kind, name.to_string()))
            }
        })
        .collect()
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_scutil_vpn(output: &str) -> Vec<String> {
    output
        .lines()
        .filter(|line| line.trim_start().starts_with('*') && line.contains("(Connected)"))
        .filter_map(|line| {
            let name = line.split('\t').next_back().unwrap_or(line).trim();
            if name.is_empty() {
                None
            } else {
                Some(name.to_string())
            }
        })
        .collect()
}

#[cfg_attr(not(windows), allow(dead_code))]
fn parse_netsh_vpn(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() < 4 || !tokens[1].eq_ignore_ascii_case("connected") {
                return None;
            }
            let name = tokens[3..].join(" ");
            let lower = name.to_ascii_lowercase();
            let looks_like_vpn = ["vpn", "wireguard", "tailscale", "openvpn", "tap", "wintun"]
                .iter()
                .any(|needle| lower.contains(needle));
            if looks_like_vpn { Some(name) } else { None }
        })
        .collect()
}

/// Public IP address. Only collected when the `public_ip` flag is enabled,
/// because it makes an outbound HTTPS request.
fn public_ip() -> Option<String> {
    for (program, args) in [
        (
            "curl",
            &["-fsS", "--max-time", "3", "https://api.ipify.org"][..],
        ),
        (
            "wget",
            &["-qO-", "--timeout=3", "https://api.ipify.org"][..],
        ),
    ] {
        if let Some(text) = cmd::run(program, args, Duration::from_secs(4)) {
            let candidate = text.trim();
            if candidate.parse::<std::net::IpAddr>().is_ok() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

/// Terminal emulator name and version when known.
fn terminal() -> Option<String> {
    if std::env::var_os("WT_SESSION").is_some() {
        return Some("Windows Terminal".to_string());
    }

    if let Ok(program) = std::env::var("TERM_PROGRAM")
        && !program.is_empty()
    {
        return Some(match std::env::var("TERM_PROGRAM_VERSION") {
            Ok(version) if !version.is_empty() => format!("{program} {version}"),
            _ => program,
        });
    }

    for key in ["TERMINAL", "TERM"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim();
            if !value.is_empty()
                && value != "dumb"
                && value != "unknown"
                && value != "xdg-terminal-exec"
            {
                return Some(value.to_string());
            }
        }
    }

    None
}

/// Message locale from the environment.
fn locale() -> Option<String> {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// System timezone.
fn timezone() -> Option<String> {
    if let Ok(tz) = std::env::var("TZ")
        && !tz.trim().is_empty()
    {
        return Some(tz.trim().to_string());
    }

    if let Ok(link) = std::fs::read_link("/etc/localtime") {
        let path = link.to_string_lossy();
        if let Some((_, zone)) = path.split_once("zoneinfo/") {
            return Some(zone.to_string());
        }
    }

    read_trimmed("/etc/timezone")
        .or_else(|| command("timedatectl", &["show", "-p", "Timezone", "--value"]))
        .or_else(|| {
            if cfg!(windows) {
                command("tzutil", &["/g"])
            } else {
                None
            }
        })
}

/// Current local date and time.
fn time() -> Option<String> {
    let (year, month, day, hour, minute, second) = local_time_parts()?;
    Some(format!(
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"
    ))
}

#[cfg(unix)]
fn local_time_parts() -> Option<(i32, i32, i32, i32, i32, i32)> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r writes into the provided tm and returns it or null.
    let result = unsafe { libc::localtime_r(&now, &mut tm) };
    if result.is_null() {
        return None;
    }
    Some((
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
    ))
}

#[cfg(windows)]
fn local_time_parts() -> Option<(i32, i32, i32, i32, i32, i32)> {
    use winapi::um::minwinbase::SYSTEMTIME;
    use winapi::um::sysinfoapi::GetLocalTime;

    let mut time: SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut time) };
    Some((
        time.wYear as i32,
        time.wMonth as i32,
        time.wDay as i32,
        time.wHour as i32,
        time.wMinute as i32,
        time.wSecond as i32,
    ))
}

#[cfg(not(any(unix, windows)))]
fn local_time_parts() -> Option<(i32, i32, i32, i32, i32, i32)> {
    None
}

/// Motherboard vendor and model.
fn board() -> Option<String> {
    let vendor = read_trimmed("/sys/class/dmi/id/board_vendor");
    let name = read_trimmed("/sys/class/dmi/id/board_name");

    match (vendor, name) {
        (Some(vendor), Some(name)) => Some(format!("{vendor} {name}")),
        (None, Some(name)) => Some(name),
        (Some(vendor), None) => Some(vendor),
        (None, None) => None,
    }
}

/// BIOS/UEFI firmware version and date.
fn bios() -> Option<String> {
    let version = read_trimmed("/sys/class/dmi/id/bios_version")?
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" )", ")");
    match read_trimmed("/sys/class/dmi/id/bios_date") {
        Some(date) => Some(format!("{version} ({date})")),
        None => Some(version),
    }
}

/// Whether the machine booted in UEFI or legacy BIOS mode.
fn boot_mode() -> Option<String> {
    if std::path::Path::new("/sys/firmware/efi").exists() {
        return Some("UEFI".to_string());
    }

    if cfg!(windows) {
        if std::path::Path::new("C:\\Windows\\Boot\\EFI").exists() {
            return Some("UEFI".to_string());
        }
        return Some("BIOS".to_string());
    }

    if std::path::Path::new("/proc").exists() {
        return Some("BIOS (Legacy)".to_string());
    }

    None
}

/// Virtual machine or container detection.
fn virtualization() -> Option<String> {
    if std::path::Path::new("/.dockerenv").exists() {
        return Some("Docker".to_string());
    }

    if let Ok(container) = std::env::var("container")
        && !container.trim().is_empty()
    {
        return Some(container);
    }

    let vendor = read_trimmed("/sys/class/dmi/id/sys_vendor").unwrap_or_default();
    let product = read_trimmed("/sys/class/dmi/id/product_name").unwrap_or_default();
    let haystack = format!("{vendor} {product}").to_lowercase();

    let signatures: [(&str, &str); 10] = [
        ("qemu", "QEMU/KVM"),
        ("kvm", "KVM"),
        ("vmware", "VMware"),
        ("virtualbox", "VirtualBox"),
        ("innotek", "VirtualBox"),
        ("microsoft corporation", "Hyper-V"),
        ("xen", "Xen"),
        ("bochs", "Bochs"),
        ("parallels", "Parallels"),
        ("digital ocean", "DigitalOcean"),
    ];

    for (needle, name) in signatures {
        if haystack.contains(needle) {
            return Some(name.to_string());
        }
    }

    match command("systemd-detect-virt", &[]).as_deref() {
        Some("none") | None => {
            if cfg!(target_os = "linux") {
                Some("Bare metal".to_string())
            } else {
                None
            }
        }
        Some(other) => Some(other.to_string()),
    }
}

/// GPU kernel driver(s) and total VRAM.
fn gpu_driver() -> Option<String> {
    let entries = std::fs::read_dir("/sys/class/drm").ok()?;
    let mut drivers: Vec<String> = Vec::new();
    let mut vram: u64 = 0;

    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }

        if let Some(uevent) = read_trimmed(&format!("/sys/class/drm/{name}/device/uevent")) {
            for line in uevent.lines() {
                if let Some(driver) = line.strip_prefix("DRIVER=")
                    && !drivers.iter().any(|known| known == driver)
                {
                    drivers.push(driver.to_string());
                }
            }
        }

        if let Some(total) =
            read_trimmed(&format!("/sys/class/drm/{name}/device/mem_info_vram_total"))
        {
            vram += total.parse::<u64>().unwrap_or(0);
        }
    }

    if drivers.is_empty() {
        return None;
    }

    let mut result = drivers.join(", ");
    if vram > 0 {
        result.push_str(&format!(" ({})", human_size(vram)));
    }
    Some(result)
}

/// Estimated battery time remaining.
fn battery_time() -> Option<String> {
    let entries = std::fs::read_dir("/sys/class/power_supply").ok()?;
    let mut remaining_wh = 0.0f64;
    let mut power_w = 0.0f64;

    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }

        let path = entry.path();
        let read = |file: &str| -> Option<f64> {
            std::fs::read_to_string(path.join(file))
                .ok()?
                .trim()
                .parse()
                .ok()
        };

        if let (Some(energy), Some(power)) = (read("energy_now"), read("power_now")) {
            remaining_wh += energy / 1_000_000.0;
            power_w += power / 1_000_000.0;
        } else if let (Some(charge), Some(voltage), Some(current)) =
            (read("charge_now"), read("voltage_now"), read("current_now"))
        {
            remaining_wh += charge * voltage / 1e12;
            power_w += current * voltage / 1e12;
        }
    }

    if power_w <= 0.0 {
        return None;
    }

    let hours = remaining_wh / power_w;
    Some(format!(
        "{}h {:02}m remaining",
        hours.floor() as u64,
        ((hours % 1.0) * 60.0) as u64
    ))
}

/// Light or dark color scheme.
fn dark_mode() -> Option<String> {
    if let Some(scheme) = gsettings("org.gnome.desktop.interface", "color-scheme") {
        let scheme = scheme.to_lowercase();
        if scheme.contains("dark") {
            return Some("Dark".to_string());
        }
        if scheme.contains("light") {
            return Some("Light".to_string());
        }
    }

    if let Some(theme) = gsettings("org.gnome.desktop.interface", "gtk-theme") {
        return Some(
            if theme.to_lowercase().contains("dark") {
                "Dark"
            } else {
                "Light"
            }
            .to_string(),
        );
    }

    if cfg!(windows) {
        let output = command(
            "reg",
            &[
                "query",
                "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
                "/v",
                "AppsUseLightTheme",
            ],
        )?;
        if output.contains("0x0") {
            return Some("Dark".to_string());
        }
        if output.contains("0x1") {
            return Some("Light".to_string());
        }
    }

    None
}

/// 1/5/15 minute load average.
fn load_average() -> Option<String> {
    if let Some(loadavg) = read_trimmed("/proc/loadavg") {
        let values: Vec<&str> = loadavg.split_whitespace().take(3).collect();
        if values.len() == 3 {
            return Some(values.join(" "));
        }
    }

    if cfg!(any(target_os = "macos", target_os = "freebsd"))
        && let Some(output) = command("sysctl", &["-n", "vm.loadavg"])
    {
        let values: Vec<&str> = output
            .trim_matches(|ch| ch == '{' || ch == '}' || ch == ' ' || ch == '\t')
            .split_whitespace()
            .take(3)
            .collect();
        if values.len() == 3 {
            return Some(values.join(" "));
        }
    }

    None
}

/// Number of running processes.
fn processes() -> Option<String> {
    if cfg!(target_os = "linux")
        && let Ok(entries) = std::fs::read_dir("/proc")
    {
        let count = entries
            .filter_map(Result::ok)
            .filter(|entry| {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                !name.is_empty() && name.chars().all(|ch| ch.is_ascii_digit())
            })
            .count();
        if count > 0 {
            return Some(count.to_string());
        }
    }

    if cfg!(windows)
        && let Some(output) = command("tasklist", &["/NH"])
        && let Some(count) = count_process_lines(&output)
    {
        return Some(count.to_string());
    }

    if let Some(output) = command("ps", &["-e", "-o", "pid="])
        && let Some(count) = count_process_lines(&output)
    {
        return Some(count.to_string());
    }

    None
}

fn count_process_lines(output: &str) -> Option<usize> {
    let count = output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    if count > 0 { Some(count) } else { None }
}

/// Logged-in users.
fn users() -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    if let Some(output) = command("who", &[]) {
        for line in output.lines() {
            if let Some(name) = line.split_whitespace().next()
                && !names.iter().any(|known| known == name)
            {
                names.push(name.to_string());
            }
        }
    }

    // Fall back to the current user when no session is recorded (common in
    // containers, SSH daemons and non-interactive shells).
    if names.is_empty()
        && let Ok(user) = std::env::var("USER").or_else(|_| std::env::var("USERNAME"))
        && !user.trim().is_empty()
    {
        names.push(user);
    }

    if names.is_empty() {
        return None;
    }

    Some(format!("{} ({})", names.len(), names.join(", ")))
}

/// PID 1 / init system.
fn init() -> Option<String> {
    if cfg!(windows) {
        return Some("Windows".to_string());
    }

    let name = command("ps", &["-p", "1", "-o", "comm="])?;
    let name = name.trim().to_string();

    if name == "systemd"
        && let Some(version) = command("systemctl", &["--version"])
        && let Some(first) = version.lines().next()
    {
        return Some(first.trim().to_string());
    }

    Some(name)
}

/// Wayland, X11 or the Windows desktop.
fn display_server() -> Option<String> {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        return Some("Wayland".to_string());
    }
    if std::env::var_os("DISPLAY").is_some() {
        return Some("X11".to_string());
    }
    if cfg!(windows) {
        return Some("Windows".to_string());
    }
    None
}

/// UI font.
fn font() -> Option<String> {
    gsettings("org.gnome.desktop.interface", "font-name")
        .or_else(|| xfconf("xsettings", "/Gtk/FontName"))
}

/// Audio server or sound card.
fn sound() -> Option<String> {
    if cfg!(target_os = "linux") {
        if let Some(info) = command("pactl", &["info"])
            && let Some(server) = parse_pactl_info(&info)
        {
            return Some(server);
        }
        if let Some(cards) = read_trimmed("/proc/asound/cards")
            && let Some(card) = parse_asound_cards(&cards)
        {
            return Some(card);
        }
        if std::path::Path::new("/proc/asound").exists() {
            return Some("ALSA".to_string());
        }
    }
    if cfg!(target_os = "macos") {
        return Some("CoreAudio".to_string());
    }
    if cfg!(windows) {
        return Some("Windows Audio".to_string());
    }
    if cfg!(target_os = "freebsd") {
        return Some("OSS".to_string());
    }
    None
}

fn parse_pactl_info(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let server = line.trim().strip_prefix("Server Name:")?.trim();
        if server.is_empty() {
            None
        } else {
            Some(server.to_string())
        }
    })
}

fn parse_asound_cards(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let (_, rest) = line.split_once("]:")?;
        let card = rest.trim();
        if card.is_empty() || card.contains("no soundcards") {
            None
        } else {
            Some(card.to_string())
        }
    })
}

/// Current desktop wallpaper path.
fn wallpaper() -> Option<String> {
    if cfg!(target_os = "linux") {
        for key in ["picture-uri", "picture-uri-dark"] {
            if let Some(value) = gsettings("org.gnome.desktop.background", key)
                && let Some(path) = parse_wallpaper_uri(&value)
            {
                return Some(path);
            }
        }
        if let Some(path) = kde_wallpaper() {
            return Some(path);
        }
        if let Some(path) = xfce_wallpaper() {
            return Some(path);
        }
        if let Some(path) = nitrogen_wallpaper() {
            return Some(path);
        }
        if let Some(path) = hyprpaper_wallpaper() {
            return Some(path);
        }
    }
    if cfg!(target_os = "macos")
        && let Some(output) = command(
            "osascript",
            &[
                "-e",
                "tell application \"System Events\" to get picture of current desktop",
            ],
        )
    {
        let path = output.trim().trim_matches('"').to_string();
        if !path.is_empty() {
            return Some(path);
        }
    }
    if cfg!(windows)
        && let Some(output) = command(
            "reg",
            &["query", "HKCU\\Control Panel\\Desktop", "/v", "WallPaper"],
        )
        && let Some(path) = parse_reg_wallpaper(&output)
    {
        return Some(path);
    }
    None
}

fn parse_wallpaper_uri(value: &str) -> Option<String> {
    let value = value.trim().trim_matches('\'');
    if value.is_empty() || value == "none" {
        return None;
    }
    let path = value.strip_prefix("file://").unwrap_or(value);
    let decoded = percent_decode(path);
    if decoded.is_empty() {
        None
    } else {
        Some(decoded)
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let Ok(byte) = u8::from_str_radix(&value[index + 1..index + 3], 16)
        {
            out.push(byte);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn kde_wallpaper() -> Option<String> {
    let home = dirs::home_dir()?;
    let config =
        std::fs::read_to_string(home.join(".config/plasma-org.kde.plasma.desktop-appletsrc"))
            .ok()?;
    let mut image = None;
    for line in config.lines() {
        if let Some(value) = line.trim().strip_prefix("Image=") {
            let value = value.trim();
            if !value.is_empty() {
                image = Some(value.to_string());
            }
        }
    }
    image.and_then(|value| parse_wallpaper_uri(&value))
}

fn xfce_wallpaper() -> Option<String> {
    let properties = command("xfconf-query", &["-c", "xfce4-desktop", "-l"])?;
    let property = properties
        .lines()
        .map(str::trim)
        .find(|line| line.ends_with("/last-image"))?;
    let value = command("xfconf-query", &["-c", "xfce4-desktop", "-p", property])?;
    parse_wallpaper_uri(&value)
}

fn nitrogen_wallpaper() -> Option<String> {
    let home = dirs::home_dir()?;
    let config = std::fs::read_to_string(home.join(".config/nitrogen/bg-saved.cfg")).ok()?;
    config.lines().find_map(|line| {
        let value = line.trim().strip_prefix("file=")?.trim();
        parse_wallpaper_uri(value)
    })
}

fn hyprpaper_wallpaper() -> Option<String> {
    let home = dirs::home_dir()?;
    let config = std::fs::read_to_string(home.join(".config/hypr/hyprpaper.conf")).ok()?;
    for line in config.lines() {
        let line = line.trim();
        if let Some(value) = line.strip_prefix("wallpaper") {
            let value = value.trim_start_matches([' ', '=']).trim();
            let path = value.rsplit(',').next().unwrap_or(value).trim();
            if let Some(path) = parse_wallpaper_uri(path) {
                return Some(path);
            }
        }
        if let Some(value) = line.strip_prefix("preload") {
            let value = value.trim_start_matches([' ', '=']).trim();
            if let Some(path) = parse_wallpaper_uri(value) {
                return Some(path);
            }
        }
    }
    None
}

fn parse_reg_wallpaper(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let (_, value) = line.split_once("REG_SZ")?;
        let path = value.trim();
        if path.is_empty() {
            None
        } else {
            Some(path.to_string())
        }
    })
}

/// Editor from `$VISUAL` or `$EDITOR`.
fn editor() -> Option<String> {
    editor_from(
        std::env::var("VISUAL").ok().as_deref(),
        std::env::var("EDITOR").ok().as_deref(),
    )
}

fn editor_from(visual: Option<&str>, editor: Option<&str>) -> Option<String> {
    for value in [visual, editor].into_iter().flatten() {
        let value = value.trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_names_are_unique() {
        let mut names: Vec<&str> = EXTRA_MODULES.iter().map(|module| module.name).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), EXTRA_MODULES.len());
    }

    #[test]
    fn every_module_is_findable() {
        for module in EXTRA_MODULES {
            assert!(find(module.name).is_some(), "{} not found", module.name);
        }
        assert!(find("does-not-exist").is_none());
    }

    #[test]
    fn counts_process_lines() {
        assert_eq!(count_process_lines("1\n2\n3\n"), Some(3));
        assert_eq!(count_process_lines("  \n\n"), None);
    }

    #[test]
    fn parses_macos_swap_fields() {
        let output = "total = 2048.00M  used = 512.00M  free = 1536.00M  (encrypted)";
        assert_eq!(
            parse_swap_field(output, "total ="),
            Some(2048 * 1024 * 1024)
        );
        assert_eq!(parse_swap_field(output, "used ="), Some(512 * 1024 * 1024));
        assert_eq!(parse_swap_field(output, "missing ="), None);
        assert_eq!(
            parse_swap_field("total = 1024.00 M", "total ="),
            Some(1024 * 1024 * 1024)
        );
    }

    #[test]
    fn parses_sound_and_wallpaper_outputs() {
        assert_eq!(
            parse_pactl_info("Server Name: PulseAudio (on PipeWire 1.0.0)\nServer Version: 1.0"),
            Some("PulseAudio (on PipeWire 1.0.0)".to_string())
        );
        assert_eq!(
            parse_asound_cards(" 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n"),
            Some("HDA-Intel - HDA Intel PCH".to_string())
        );
        assert_eq!(parse_asound_cards("--- no soundcards ---\n"), None);
        assert_eq!(
            parse_wallpaper_uri("file:///home/me/My%20Wall.png"),
            Some("/home/me/My Wall.png".to_string())
        );
        assert_eq!(parse_wallpaper_uri("'none'"), None);
        assert_eq!(
            parse_reg_wallpaper("    WallPaper    REG_SZ    C:\\Users\\me\\wall.jpg\n"),
            Some("C:\\Users\\me\\wall.jpg".to_string())
        );
        assert_eq!(
            editor_from(Some("nvim"), Some("vim")),
            Some("nvim".to_string())
        );
        assert_eq!(editor_from(None, Some("vim")), Some("vim".to_string()));
        assert_eq!(editor_from(Some("  "), None), None);
    }

    #[test]
    fn formats_human_sizes() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1024), "1.0 KiB");
        assert_eq!(human_size(2 * 1024 * 1024 * 1024), "2.0 GiB");
    }

    #[test]
    fn collectors_do_not_panic() {
        for module in EXTRA_MODULES {
            if module.name == "public_ip" {
                continue;
            }
            let _ = (module.collect)();
        }
    }

    #[test]
    fn parses_wifi_outputs() {
        assert_eq!(
            parse_nmcli_wifi("no:Other\nyes:HomeNet\nyes:Guest"),
            Some("HomeNet".to_string())
        );
        assert_eq!(parse_nmcli_wifi("no:Other"), None);
        assert_eq!(
            parse_iw_dev("phy#0\n\tInterface wlan0\n\t\tifindex 3\n\tInterface wlan1\n"),
            vec!["wlan0".to_string(), "wlan1".to_string()]
        );
        assert_eq!(
            parse_iw_link("Connected to aa:bb\n\tSSID: HomeNet\n\ttype managed"),
            Some("HomeNet".to_string())
        );
        assert_eq!(parse_iw_link("Not connected."), None);
        assert_eq!(
            parse_iwconfig("wlan0 IEEE 802.11 ESSID:\"HomeNet\"\n"),
            Some("HomeNet".to_string())
        );
        assert_eq!(parse_iwconfig("wlan0 ESSID:off/any\n"), None);
        assert_eq!(
            parse_networksetup("Current Wi-Fi Network: HomeNet\n"),
            Some("HomeNet".to_string())
        );
        assert_eq!(
            parse_networksetup("Current Wi-Fi Network: not associated\n"),
            None
        );
        assert_eq!(
            parse_airport("     SSID: HomeNet\n     BSSID: aa:bb\n"),
            Some("HomeNet".to_string())
        );
        assert_eq!(
            parse_netsh_wlan("    Name : Wi-Fi\n    SSID : HomeNet\n    BSSID : aa\n"),
            Some("HomeNet".to_string())
        );
        assert_eq!(
            parse_ifconfig_ssid("wlan0: flags=8843\n\tssid HomeNet channel 6\n"),
            Some("HomeNet".to_string())
        );
    }

    #[test]
    fn parses_vpn_interfaces_and_outputs() {
        assert_eq!(vpn_kind("wg0"), Some("WireGuard"));
        assert_eq!(vpn_kind("tun0"), Some("OpenVPN"));
        assert_eq!(vpn_kind("tailscale0"), Some("Tailscale"));
        assert_eq!(vpn_kind("zt1234"), Some("ZeroTier"));
        assert_eq!(vpn_kind("tunl0"), None);
        assert_eq!(vpn_kind("eth0"), None);
        assert_eq!(
            parse_nmcli_vpn("vpn:Work VPN\nwireguard:wg0\n802-3-ethernet:eth0\n"),
            vec![
                ("VPN", "Work VPN".to_string()),
                ("WireGuard", "wg0".to_string())
            ]
        );
        assert_eq!(
            parse_scutil_vpn("* (Connected)\tABC-123\tWork VPN\n  (Disconnected)\tDEF\tHome\n"),
            vec!["Work VPN".to_string()]
        );
        assert_eq!(
            parse_netsh_vpn(
                "Enabled  Connected  Dedicated  Work VPN\nEnabled  Disconnected  Dedicated  Wi-Fi\n"
            ),
            vec!["Work VPN".to_string()]
        );
    }
}
