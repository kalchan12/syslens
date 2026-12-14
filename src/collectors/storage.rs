use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::model::{DiskInfo, FilesystemInfo, PartitionInfo, StorageReport};
use crate::sysfs::{
    format_bytes_short, read_trimmed, read_u64, saturating_pct, sorted_dir_entries,
};

/// Block usage statistics returned by `statvfs`.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct VfsStat {
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub avail: u64,
    pub inodes_total: u64,
    pub inodes_used: u64,
}

const SKIP_BLOCK_PREFIXES: &[&str] = &["loop", "ram", "dm-", "zram", "nbd", "sr"];
const PSEUDO_FSTYPES: &[&str] = &[
    "tmpfs",
    "devtmpfs",
    "proc",
    "sysfs",
    "cgroup",
    "cgroup2",
    "efivarfs",
    "devpts",
    "pstore",
    "securityfs",
    "selinuxfs",
    "hugetlbfs",
    "mqueue",
    "debugfs",
    "tracefs",
    "configfs",
    "binfmt_misc",
    "autofs",
    "overlay",
    "squashfs",
    "iso9660",
];

fn disk_bytes(path: &Path) -> u64 {
    read_u64(&path.join("size"))
        .unwrap_or(0)
        .saturating_mul(512)
}

fn is_virtual_block(name: &str) -> bool {
    SKIP_BLOCK_PREFIXES.iter().any(|p| name.starts_with(p))
}

fn is_partition_of(entry_name: &str, disk_name: &str) -> bool {
    entry_name
        .strip_prefix(disk_name)
        .and_then(|rest| rest.chars().next())
        .is_some_and(|ch| ch.is_ascii_digit() || ch == 'p')
}

fn partition_sort_key(part_name: &str, disk_name: &str) -> (u64, String) {
    let suffix = part_name.strip_prefix(disk_name).unwrap_or(part_name);
    let digits = suffix.strip_prefix('p').unwrap_or(suffix);
    let num = digits.parse::<u64>().unwrap_or(u64::MAX);
    (num, part_name.to_string())
}

/// Query filesystem capacity via `libc::statvfs`.
pub fn query_statvfs(path: &Path) -> VfsStat {
    let Ok(cpath) = std::ffi::CString::new(path.to_string_lossy().as_ref()) else {
        return VfsStat::default();
    };

    unsafe {
        let mut stat: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(cpath.as_ptr(), &mut stat) == 0 {
            let frsize = if stat.f_frsize > 0 {
                stat.f_frsize as u64
            } else {
                stat.f_bsize as u64
            };
            let total = (stat.f_blocks as u64).saturating_mul(frsize);
            let free = (stat.f_bfree as u64).saturating_mul(frsize);
            let avail = (stat.f_bavail as u64).saturating_mul(frsize);
            let used = total.saturating_sub(free);
            let inodes_total = stat.f_files as u64;
            let inodes_used = inodes_total.saturating_sub(stat.f_ffree as u64);
            VfsStat {
                total,
                used,
                free,
                avail,
                inodes_total,
                inodes_used,
            }
        } else {
            VfsStat::default()
        }
    }
}

fn parse_mount_map(mounts_content: &str) -> HashMap<String, String> {
    let mut mounts = HashMap::new();
    for line in mounts_content.lines() {
        let mut parts = line.split_whitespace();
        let (Some(dev), Some(mnt)) = (parts.next(), parts.next()) else {
            continue;
        };
        if let Some(dev_name) = dev.strip_prefix("/dev/") {
            if !dev_name.is_empty() {
                mounts.insert(dev_name.to_string(), mnt.to_string());
            }
        }
    }
    mounts
}

fn collect_disks(block_dir: &Path, mounts: &HashMap<String, String>) -> Vec<DiskInfo> {
    if !block_dir.is_dir() {
        return Vec::new();
    }

    let disk_paths = sorted_dir_entries(block_dir, |name, path| {
        path.is_dir() && !is_virtual_block(name)
    });

    let mut disks = Vec::with_capacity(disk_paths.len());
    for disk_path in disk_paths {
        let disk_name = disk_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let size_bytes = disk_bytes(&disk_path);
        let model = read_trimmed(&disk_path.join("device/model"));
        let media_type = match read_u64(&disk_path.join("queue/rotational")) {
            Some(0) => Some(
                if disk_name.starts_with("nvme") {
                    "NVMe SSD"
                } else {
                    "SSD"
                }
                .to_string(),
            ),
            Some(1) => Some("HDD".to_string()),
            _ => None,
        };
        let removable = read_u64(&disk_path.join("removable")).unwrap_or(0) == 1;

        let mut part_paths =
            sorted_dir_entries(&disk_path, |name, _| is_partition_of(name, &disk_name));
        part_paths.sort_by_key(|p| {
            let pname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            partition_sort_key(pname, &disk_name)
        });
        let mut partitions = Vec::with_capacity(part_paths.len());
        for part_path in part_paths {
            let part_name = part_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let part_bytes = disk_bytes(&part_path);
            let mount = mounts.get(&part_name).cloned();

            partitions.push(PartitionInfo {
                name: part_name,
                size_bytes: part_bytes,
                size_human: format_bytes_short(part_bytes),
                mount,
            });
        }

        disks.push(DiskInfo {
            name: disk_name,
            size_bytes,
            size_human: format_bytes_short(size_bytes),
            model,
            media_type,
            removable,
            partitions,
        });
    }

    disks
}

fn collect_filesystems<F>(mounts_content: &str, mut vfs_query: F) -> Vec<FilesystemInfo>
where
    F: FnMut(&Path) -> VfsStat,
{
    let mut filesystems = Vec::new();
    for line in mounts_content.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let device = parts[0];
        let mount_point = parts[1];
        let fstype = parts[2];

        if PSEUDO_FSTYPES.contains(&fstype) {
            continue;
        }

        let stat = vfs_query(Path::new(mount_point));
        if stat.total == 0 {
            continue;
        }

        filesystems.push(FilesystemInfo {
            device: device.to_string(),
            mount_point: mount_point.to_string(),
            fs_type: fstype.to_string(),
            total_bytes: stat.total,
            used_bytes: stat.used,
            avail_bytes: stat.avail,
            total_human: format_bytes_short(stat.total),
            used_human: format_bytes_short(stat.used),
            avail_human: format_bytes_short(stat.avail),
            use_percent: saturating_pct(stat.used, stat.total),
            inodes_total: stat.inodes_total,
            inodes_used: stat.inodes_used,
            inodes_use_percent: saturating_pct(stat.inodes_used, stat.inodes_total),
        });
    }

    filesystems
}

/// Collect storage and filesystem data from custom `sys_root`, `proc_root`, and `statvfs` provider.
pub fn collect_with_vfs<F>(
    sys_root: &Path,
    proc_root: &Path,
    vfs_query: F,
) -> Result<StorageReport, String>
where
    F: FnMut(&Path) -> VfsStat,
{
    let mounts_content = fs::read_to_string(proc_root.join("mounts")).unwrap_or_default();
    let mounts = parse_mount_map(&mounts_content);
    let disks = collect_disks(&sys_root.join("block"), &mounts);
    let filesystems = collect_filesystems(&mounts_content, vfs_query);

    Ok(StorageReport { disks, filesystems })
}

/// Collect storage devices and mounted filesystems from `/sys` and `/proc`.
pub fn collect() -> Result<StorageReport, String> {
    collect_with_vfs(Path::new("/sys"), Path::new("/proc"), query_statvfs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_storage_from_synthetic_roots() {
        let root = TestRoot::new("storage");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");

        root.write("sys/block/nvme0n1/size", "2097152\n"); // 1 GiB
        root.write("sys/block/nvme0n1/device/model", "Samsung SSD 980\n");
        root.write("sys/block/nvme0n1/queue/rotational", "0\n");
        root.write("sys/block/nvme0n1/removable", "0\n");
        root.write("sys/block/nvme0n1/nvme0n1p1/size", "1048576\n"); // 512 MiB
        root.write("sys/block/nvme0n1/nvme0n1p2/size", "524288\n");
        root.write("sys/block/nvme0n1/nvme0n1p10/size", "524288\n");
        root.write("sys/block/loop0/size", "1024\n"); // virtual device must be skipped

        root.write(
            "proc/mounts",
            "/dev/nvme0n1p1 / ext4 rw,relatime 0 0\ntmpfs /run tmpfs rw 0 0\n/dev/loop0 /snap/core squashfs ro 0 0\n",
        );

        let report = collect_with_vfs(&sys_root, &proc_root, |mnt| {
            if mnt == Path::new("/") {
                VfsStat {
                    total: 1_073_741_824,
                    used: 536_870_912,
                    free: 536_870_912,
                    avail: 500_000_000,
                    inodes_total: 1000,
                    inodes_used: 250,
                }
            } else {
                VfsStat::default()
            }
        })
        .expect("storage collection succeeds");

        assert_eq!(report.disks.len(), 1);
        let disk = &report.disks[0];
        assert_eq!(disk.name, "nvme0n1");
        assert_eq!(disk.size_bytes, 2097152 * 512);
        assert_eq!(disk.size_human, "1.00G");
        assert_eq!(disk.model.as_deref(), Some("Samsung SSD 980"));
        assert_eq!(disk.media_type.as_deref(), Some("NVMe SSD"));
        assert!(!disk.removable);
        assert_eq!(disk.partitions.len(), 3);
        assert_eq!(disk.partitions[0].name, "nvme0n1p1");
        assert_eq!(disk.partitions[1].name, "nvme0n1p2");
        assert_eq!(disk.partitions[2].name, "nvme0n1p10");
        assert_eq!(disk.partitions[0].mount.as_deref(), Some("/"));

        assert_eq!(report.filesystems.len(), 1);
        assert_eq!(report.filesystems[0].mount_point, "/");
        assert_eq!(report.filesystems[0].use_percent, 50);
        assert_eq!(report.filesystems[0].inodes_use_percent, 25);
    }

    #[test]
    fn test_vfs_stat_default() {
        let stat = VfsStat {
            total: 1000,
            used: 400,
            free: 600,
            avail: 550,
            ..Default::default()
        };
        assert_eq!(stat.total, 1000);
        assert_eq!(stat.used, 400);
        assert_eq!(stat.free, 600);
    }
}
