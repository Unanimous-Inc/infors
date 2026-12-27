use std::process::Command;
use std::time::Duration;

use crate::modules::{
    cmd,
    enums::{DiskDisplay, DiskSubtitle},
    utils::get_bar,
};

pub fn get_disks(
    subtitle_mode: DiskSubtitle,
    display_mode: DiskDisplay,
    paths: Option<Vec<&str>>,
) -> Option<Vec<(String, String)>> {
    let mount_points: Vec<String> = match paths {
        Some(paths) => paths.into_iter().map(str::to_string).collect(),
        None => default_mount_points(),
    };

    if mount_points.is_empty() {
        return None;
    }

    let mut args: Vec<&str> = vec!["-P", "-h"];
    args.extend(mount_points.iter().map(String::as_str));

    let output = cmd::output(Command::new("df").args(args), Duration::from_millis(1000))?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    Some(parse_disk_output(&stdout, subtitle_mode, display_mode))
}

/// Real mounted filesystems, deduplicated by device, with `/` first.
fn default_mount_points() -> Vec<String> {
    let mut mounts = Vec::new();
    let mut devices: Vec<String> = Vec::new();

    if let Ok(contents) = std::fs::read_to_string("/proc/self/mounts") {
        for line in contents.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 3 {
                continue;
            }
            let (device, mount, fs_type) = (fields[0], fields[1], fields[2]);
            if !is_real_filesystem(fs_type, mount) {
                continue;
            }
            if devices.iter().any(|known| known == device) {
                continue;
            }
            devices.push(device.to_string());
            mounts.push(mount.to_string());
        }
    }

    match mounts.iter().position(|mount| mount == "/") {
        Some(index) => {
            let root = mounts.remove(index);
            mounts.insert(0, root);
        }
        None => mounts.insert(0, "/".to_string()),
    }

    mounts
}

/// Filters out virtual, container and network filesystems that add noise
/// (or can block `df` when a remote server is unreachable).
fn is_real_filesystem(fs_type: &str, mount: &str) -> bool {
    const PSEUDO: &[&str] = &[
        "proc",
        "sysfs",
        "devtmpfs",
        "devpts",
        "tmpfs",
        "cgroup",
        "cgroup2",
        "pstore",
        "bpf",
        "debugfs",
        "tracefs",
        "securityfs",
        "sockfs",
        "pipefs",
        "ramfs",
        "hugetlbfs",
        "mqueue",
        "configfs",
        "fusectl",
        "autofs",
        "efivarfs",
        "binfmt_misc",
        "rpc_pipefs",
        "selinuxfs",
        "nsfs",
        "overlay",
        "squashfs",
        "fuse.gvfsd-fuse",
        "fuse.portal",
    ];
    const NETWORK: &[&str] = &[
        "nfs",
        "nfs4",
        "cifs",
        "smb3",
        "smbfs",
        "sshfs",
        "fuse.sshfs",
        "9p",
        "ceph",
        "glusterfs",
    ];

    if PSEUDO.contains(&fs_type) || NETWORK.contains(&fs_type) {
        return false;
    }

    if fs_type.starts_with("fuse.") && !fs_type.starts_with("fuse.sshfs") {
        return false;
    }

    !(mount.starts_with("/snap")
        || mount.starts_with("/var/lib/docker")
        || mount.starts_with("/var/lib/containers"))
}

fn parse_disk_output(
    stdout: &str,
    subtitle_mode: DiskSubtitle,
    display_mode: DiskDisplay,
) -> Vec<(String, String)> {
    let lines = stdout.lines().skip(1);
    let mut results = Vec::new();

    for line in lines {
        let parts: Vec<&str> = line.split_whitespace().filter(|s| !s.is_empty()).collect();

        if parts.len() < 6 {
            continue;
        }

        let total = parts[1];
        let used = parts[2];
        let perc = parts[4].trim_end_matches('%');
        let mount = parts[5];

        let usage_display = format!("{} / {}", used, total);
        let perc_val = perc.parse::<u8>().unwrap_or(0);

        let final_str = match display_mode {
            DiskDisplay::Info => usage_display,
            DiskDisplay::Percentage => format!("{}% {}", perc, get_bar(perc_val)),
            DiskDisplay::InfoBar => format!("{} {}", usage_display, get_bar(perc_val)),
            DiskDisplay::BarInfo => format!("{} {}", get_bar(perc_val), usage_display),
            DiskDisplay::Bar => get_bar(perc_val),
        };

        let subtitle = match subtitle_mode {
            DiskSubtitle::Name => parts[0].to_string(),
            DiskSubtitle::Dir => mount.split('/').next_back().unwrap_or("").to_string(),
            DiskSubtitle::None => "".to_string(),
            DiskSubtitle::Mount => mount.to_string(),
        };

        let full_subtitle = if subtitle.is_empty() {
            "Disk".to_string()
        } else {
            format!("Disk ({})", subtitle)
        };

        results.push((full_subtitle, final_str));
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_df_output() -> &'static str {
        r#"Filesystem     Size  Used Avail Use% Mounted on
/dev/sda1       100G   40G   60G  40% /
tmpfs           2.0G     0  2.0G   0% /dev/shm
/dev/sdb1       200G  150G   50G  75% /mnt/data
"#
    }

    #[test]
    fn test_parse_info_display_mount_subtitle() {
        let result = parse_disk_output(sample_df_output(), DiskSubtitle::Mount, DiskDisplay::Info);

        assert_eq!(result.len(), 3);
        assert_eq!(result[0].0, "Disk (/)");
        assert_eq!(result[0].1, "40G / 100G");
    }

    #[test]
    fn test_parse_percentage_display_dir_subtitle() {
        let result = parse_disk_output(
            sample_df_output(),
            DiskSubtitle::Dir,
            DiskDisplay::Percentage,
        );

        assert_eq!(result[2].0, "Disk (data)");
        assert!(result[2].1.starts_with("75%"));
    }

    #[test]
    fn test_parse_bar_only() {
        let result = parse_disk_output(sample_df_output(), DiskSubtitle::None, DiskDisplay::Bar);

        assert_eq!(result[0].0, "Disk");
        assert!(result[0].1.starts_with("[") && result[0].1.ends_with("]"));
        assert!(result[0].1.len() > 2); // should contain some kind of bar
    }

    #[test]
    fn test_parse_barinfo_with_name() {
        let result =
            parse_disk_output(sample_df_output(), DiskSubtitle::Name, DiskDisplay::BarInfo);

        assert_eq!(result[2].0, "Disk (/dev/sdb1)");
        assert!(result[2].1.contains("150G / 200G"));
    }

    #[test]
    fn filters_virtual_and_network_filesystems() {
        assert!(is_real_filesystem("ext4", "/"));
        assert!(is_real_filesystem("btrfs", "/home"));
        assert!(!is_real_filesystem("tmpfs", "/run"));
        assert!(!is_real_filesystem("proc", "/proc"));
        assert!(!is_real_filesystem("nfs4", "/mnt/nas"));
        assert!(!is_real_filesystem("squashfs", "/snap/core/1"));
        assert!(!is_real_filesystem("ext4", "/snap/core/1"));
    }
}
