use std::collections::BTreeMap;
use std::ffi::CStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::audit;
use crate::model::SystemReport;
use crate::sysfs::sorted_dir_entries;

/// Metadata for a saved snapshot file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
}

/// Kind of semantic difference between two snapshots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffKind {
    Added,
    Removed,
    Changed,
}

/// Single semantic difference entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub path: String,
    pub kind: DiffKind,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

/// Structured diff between a baseline snapshot and a target report or snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotDiff {
    pub baseline: String,
    #[serde(default)]
    pub target: Option<String>,
    pub entries: Vec<DiffEntry>,
    pub added_count: usize,
    pub removed_count: usize,
    pub changed_count: usize,
}

/// Resolve the default XDG snapshot directory (`$XDG_DATA_HOME/syslens/snapshots`).
pub fn default_snapshot_dir() -> Result<PathBuf, String> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(xdg).join("syslens/snapshots"));
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(home).join(".local/share/syslens/snapshots"));
    }
    Err("unable to determine snapshot directory (XDG_DATA_HOME and HOME are unset)".into())
}

/// Create `dir` if missing and enforce `0700` directory permissions.
pub fn ensure_snapshot_dir(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("failed to create snapshot directory {}: {e}", dir.display()))?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
        .map_err(|e| format!("failed to set 0700 permissions on {}: {e}", dir.display()))?;
    Ok(())
}

fn sanitize_filename_part(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('.');
    if trimmed.is_empty() {
        "host".to_string()
    } else {
        trimmed.to_string()
    }
}

fn format_timestamp_now() -> String {
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return format!("{now}");
        }
        let mut buf = [0i8; 32];
        let fmt = c"%Y%m%d_%H%M%S";
        let len = libc::strftime(buf.as_mut_ptr(), buf.len(), fmt.as_ptr(), &tm);
        if len > 0 {
            CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
        } else {
            format!("{now}")
        }
    }
}

/// Save a [`SystemReport`] snapshot under `dir` with `0700` dir and `0600` file permissions.
pub fn save(dir: &Path, report: &SystemReport) -> Result<PathBuf, String> {
    ensure_snapshot_dir(dir)?;
    let host = sanitize_filename_part(&report.os.hostname);
    let ts = format_timestamp_now();
    let mut path = dir.join(format!("{host}_{ts}.json"));
    if path.exists() {
        for seq in 1..1000u32 {
            let candidate = dir.join(format!("{host}_{ts}_{seq}.json"));
            if !candidate.exists() {
                path = candidate;
                break;
            }
        }
    }

    let json = serde_json::to_string_pretty(report)
        .map_err(|e| format!("failed to serialize snapshot: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("failed to write {}: {e}", path.display()))?;
    let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    Ok(path)
}

/// List saved `.json` snapshots inside `dir`, sorted chronologically by filename.
pub fn list(dir: &Path) -> Result<Vec<SnapshotMeta>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let files = sorted_dir_entries(dir, |name, p| p.is_file() && name.ends_with(".json"));
    let mut out = Vec::with_capacity(files.len());
    for path in files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let size_bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        out.push(SnapshotMeta {
            name,
            path,
            size_bytes,
        });
    }
    Ok(out)
}

/// Resolve and validate a snapshot target inside `dir` against path traversal.
pub fn resolve_snapshot_path(dir: &Path, target: Option<&str>) -> Result<PathBuf, String> {
    if !dir.is_dir() {
        return Err("no snapshots found".into());
    }
    let canon_dir = fs::canonicalize(dir)
        .map_err(|e| format!("cannot canonicalize snapshot directory: {e}"))?;

    let candidate = match target {
        Some(raw) if !raw.trim().is_empty() => {
            let p = Path::new(raw);
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                canon_dir.join(p)
            }
        }
        _ => {
            let items = list(&canon_dir)?;
            items
                .last()
                .map(|m| m.path.clone())
                .ok_or_else(|| "no snapshots found".to_string())?
        }
    };

    let canon_target = fs::canonicalize(&candidate)
        .map_err(|_| format!("snapshot not found: {}", candidate.display()))?;
    if !canon_target.starts_with(&canon_dir) {
        return Err("invalid snapshot path: path traversal outside snapshot directory".into());
    }
    if !canon_target.is_file() {
        return Err(format!(
            "snapshot is not a regular file: {}",
            canon_target.display()
        ));
    }

    Ok(canon_target)
}

fn insert_unique(map: &mut serde_json::Map<String, Value>, base_key: String, val: Value) {
    if !map.contains_key(&base_key) {
        map.insert(base_key, val);
        return;
    }
    let mut seq = 2usize;
    loop {
        let candidate = format!("{base_key}#{seq}");
        if !map.contains_key(&candidate) {
            map.insert(candidate, val);
            return;
        }
        seq += 1;
    }
}

/// Build a canonical comparable JSON projection covering hardware, kernel, disks,
/// listening ports, and security/audit posture (excluding volatile counters/uptime).
/// Collections are keyed by natural identity so additions/removals do not shift indices.
fn comparable_projection(report: &SystemReport) -> Value {
    let audit = audit::evaluate(report);
    let mut security_findings = serde_json::Map::new();
    for f in &audit.findings {
        insert_unique(
            &mut security_findings,
            f.check.clone(),
            serde_json::json!({
                "severity": f.severity,
                "message": f.message,
            }),
        );
    }

    let mut disks = serde_json::Map::new();
    for d in &report.storage.disks {
        let mut parts = serde_json::Map::new();
        for p in &d.partitions {
            insert_unique(
                &mut parts,
                p.name.clone(),
                serde_json::json!({
                    "size_bytes": p.size_bytes,
                    "mount": p.mount,
                }),
            );
        }
        insert_unique(
            &mut disks,
            d.name.clone(),
            serde_json::json!({
                "size_bytes": d.size_bytes,
                "model": d.model,
                "media_type": d.media_type,
                "removable": d.removable,
                "partitions": Value::Object(parts),
            }),
        );
    }

    let mut filesystems = serde_json::Map::new();
    for f in &report.storage.filesystems {
        insert_unique(
            &mut filesystems,
            f.mount_point.clone(),
            serde_json::json!({
                "device": f.device,
                "fs_type": f.fs_type,
                "total_bytes": f.total_bytes,
            }),
        );
    }

    let mut interfaces = serde_json::Map::new();
    for n in &report.network.interfaces {
        insert_unique(
            &mut interfaces,
            n.name.clone(),
            serde_json::json!({
                "kind": n.kind,
                "mtu": n.mtu,
                "mac_address": n.mac_address,
                "operstate": n.operstate,
                "speed_mbps": n.speed_mbps,
                "duplex": n.duplex,
                "ipv4_addrs": n.ipv4_addrs,
                "ipv6_addrs": n.ipv6_addrs,
            }),
        );
    }

    let mut ports = serde_json::Map::new();
    for p in &report.ports {
        let key = format!("{:?}:{}:{}", p.protocol, p.local_addr, p.port).to_lowercase();
        insert_unique(
            &mut ports,
            key,
            serde_json::json!({
                "exposure": p.exposure,
                "uid": p.uid,
                "user": p.user,
                "service": p.service,
            }),
        );
    }

    let mut gpus = serde_json::Map::new();
    for g in &report.gpu {
        let key = g
            .slot
            .clone()
            .or_else(|| g.card.clone())
            .unwrap_or_else(|| g.description.clone());
        insert_unique(
            &mut gpus,
            key,
            serde_json::json!({
                "card": g.card,
                "description": g.description,
                "driver": g.driver,
                "vram_mb": g.vram_mb,
                "link_speed": g.link_speed,
                "link_width": g.link_width,
            }),
        );
    }

    let mut displays = serde_json::Map::new();
    for c in &report.displays.connectors {
        insert_unique(&mut displays, c.name.clone(), serde_json::json!(c));
    }

    let mut audio = serde_json::Map::new();
    for a in &report.audio.pci_devices {
        insert_unique(&mut audio, a.slot.clone(), serde_json::json!(a.description));
    }

    let mut pci = serde_json::Map::new();
    for p in &report.pci {
        insert_unique(&mut pci, p.slot.clone(), serde_json::json!(p));
    }

    let mut usb = serde_json::Map::new();
    for u in &report.usb {
        let key = format!("{}:{}@{}:{}", u.vendor_id, u.product_id, u.bus, u.device);
        insert_unique(&mut usb, key, serde_json::json!(u));
    }

    let mut cpu_vulns = serde_json::Map::new();
    for v in &report.security.cpu_vulnerabilities {
        insert_unique(
            &mut cpu_vulns,
            v.name.clone(),
            serde_json::json!({
                "status": v.status,
                "mitigated": v.mitigated,
            }),
        );
    }

    serde_json::json!({
        "os": {
            "id": report.os.id,
            "pretty_name": report.os.pretty_name,
            "version_id": report.os.version_id,
            "arch": report.os.arch,
            "hostname": report.os.hostname,
        },
        "kernel": {
            "name": report.kernel.name,
            "release": report.kernel.release,
            "version": report.kernel.version,
            "cmdline": report.kernel.cmdline,
            "loaded_modules": report.kernel.loaded_modules,
        },
        "dmi": report.dmi,
        "virtualization": report.virtualization,
        "cpu": {
            "model": report.cpu.model,
            "vendor": report.cpu.vendor,
            "logical_cores": report.cpu.logical_cores,
            "physical_cores": report.cpu.physical_cores,
            "cache_size": report.cpu.cache_size,
            "governor": report.cpu.governor,
            "scaling_driver": report.cpu.scaling_driver,
        },
        "memory": {
            "total_kb": report.memory.total_kb,
            "swap_total_kb": report.memory.swap_total_kb,
        },
        "gpu": Value::Object(gpus),
        "displays": Value::Object(displays),
        "audio": Value::Object(audio),
        "disks": Value::Object(disks),
        "filesystems": Value::Object(filesystems),
        "network": {
            "interfaces": Value::Object(interfaces),
            "default_gateway": report.network.default_gateway,
            "default_interface": report.network.default_interface,
            "dns_servers": report.network.dns_servers,
        },
        "ports": Value::Object(ports),
        "usb": Value::Object(usb),
        "pci": Value::Object(pci),
        "security": {
            "aslr_level": report.security.aslr_level,
            "aslr": report.security.aslr,
            "ptrace_scope": report.security.ptrace_scope,
            "kptr_restrict": report.security.kptr_restrict,
            "dmesg_restrict": report.security.dmesg_restrict,
            "unprivileged_bpf_disabled": report.security.unprivileged_bpf_disabled,
            "protected_symlinks": report.security.protected_symlinks,
            "protected_hardlinks": report.security.protected_hardlinks,
            "apparmor_enabled": report.security.apparmor_enabled,
            "apparmor_profiles": report.security.apparmor_profiles,
            "selinux": report.security.selinux,
            "lsm_stack": report.security.lsm_stack,
            "lockdown": report.security.lockdown,
            "secure_boot": report.security.secure_boot,
            "reboot_required": report.security.reboot_required,
            "failed_systemd_units": report.security.failed_systemd_units,
            "ssh": report.security.ssh,
            "firewall": report.security.firewall,
            "cpu_vulnerabilities": Value::Object(cpu_vulns),
        },
        "security_findings": Value::Object(security_findings),
    })
}

fn flatten_value(val: &Value, prefix: &str, out: &mut BTreeMap<String, String>) {
    match val {
        Value::Object(map) => {
            for (k, v) in map {
                let next = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten_value(v, &next, out);
            }
        }
        Value::Array(arr) => {
            if arr.is_empty() {
                out.insert(prefix.to_string(), "[]".to_string());
            } else {
                for (i, item) in arr.iter().enumerate() {
                    let next = format!("{prefix}[{i}]");
                    flatten_value(item, &next, out);
                }
            }
        }
        Value::Null => {
            out.insert(prefix.to_string(), "null".to_string());
        }
        Value::Bool(b) => {
            out.insert(prefix.to_string(), b.to_string());
        }
        Value::Number(n) => {
            out.insert(prefix.to_string(), n.to_string());
        }
        Value::String(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
    }
}

/// Compute a semantic diff between two [`SystemReport`] values.
pub fn diff_reports(
    baseline_name: impl Into<String>,
    old: &SystemReport,
    current: &SystemReport,
) -> SnapshotDiff {
    let mut old_flat = BTreeMap::new();
    let mut new_flat = BTreeMap::new();
    flatten_value(&comparable_projection(old), "", &mut old_flat);
    flatten_value(&comparable_projection(current), "", &mut new_flat);

    let mut keys: Vec<String> = old_flat.keys().chain(new_flat.keys()).cloned().collect();
    keys.sort();
    keys.dedup();

    let mut entries = Vec::new();
    let mut added_count = 0usize;
    let mut removed_count = 0usize;
    let mut changed_count = 0usize;

    for key in keys {
        match (old_flat.get(&key), new_flat.get(&key)) {
            (None, Some(new_v)) => {
                added_count += 1;
                entries.push(DiffEntry {
                    path: key,
                    kind: DiffKind::Added,
                    old_value: None,
                    new_value: Some(new_v.clone()),
                });
            }
            (Some(old_v), None) => {
                removed_count += 1;
                entries.push(DiffEntry {
                    path: key,
                    kind: DiffKind::Removed,
                    old_value: Some(old_v.clone()),
                    new_value: None,
                });
            }
            (Some(old_v), Some(new_v)) if old_v != new_v => {
                changed_count += 1;
                entries.push(DiffEntry {
                    path: key,
                    kind: DiffKind::Changed,
                    old_value: Some(old_v.clone()),
                    new_value: Some(new_v.clone()),
                });
            }
            _ => {}
        }
    }

    SnapshotDiff {
        baseline: baseline_name.into(),
        target: Some("current".into()),
        entries,
        added_count,
        removed_count,
        changed_count,
    }
}

/// Load a saved snapshot from `dir`, returning `(filename, report)`.
pub fn load_snapshot(dir: &Path, target: Option<&str>) -> Result<(String, SystemReport), String> {
    let path = resolve_snapshot_path(dir, target)?;
    let raw =
        fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let report: SystemReport = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse snapshot {}: {e}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("snapshot")
        .to_string();
    Ok((name, report))
}

/// Load a baseline snapshot file in `dir` and diff it against `current`.
pub fn diff_against_file(
    dir: &Path,
    target: Option<&str>,
    current: &SystemReport,
) -> Result<SnapshotDiff, String> {
    let (name, baseline_report) = load_snapshot(dir, target)?;
    Ok(diff_reports(name, &baseline_report, current))
}

/// Diff two saved snapshots inside `dir` (`old_target` -> `new_target`).
pub fn diff_between_files(
    dir: &Path,
    old_target: &str,
    new_target: &str,
) -> Result<SnapshotDiff, String> {
    let (old_name, old_report) = load_snapshot(dir, Some(old_target))?;
    let (new_name, new_report) = load_snapshot(dir, Some(new_target))?;
    let mut diff = diff_reports(old_name, &old_report, &new_report);
    diff.target = Some(new_name);
    Ok(diff)
}

/// Delete older snapshots in `dir`, keeping the newest `keep` files.
pub fn prune(dir: &Path, keep: usize) -> Result<Vec<PathBuf>, String> {
    let items = list(dir)?;
    if items.len() <= keep {
        return Ok(Vec::new());
    }
    let remove_count = items.len() - keep;
    let mut removed = Vec::with_capacity(remove_count);
    for item in items.into_iter().take(remove_count) {
        let canon = resolve_snapshot_path(dir, item.path.to_str())?;
        fs::remove_file(&canon)
            .map_err(|e| format!("failed to remove {}: {e}", canon.display()))?;
        removed.push(canon);
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        DiskInfo, KernelReport, ListeningPort, OsReport, PortExposure, PortProtocol, SecurityReport,
    };
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_save_list_and_permissions() {
        let root = TestRoot::new("snapshot_save");
        let snap_dir = root.path().join("snapshots");

        let report = SystemReport {
            os: OsReport {
                hostname: "my-host".into(),
                ..Default::default()
            },
            ..Default::default()
        };

        let saved = save(&snap_dir, &report).expect("save succeeds");
        assert!(saved.exists());
        let mode = fs::metadata(&snap_dir)
            .expect("dir metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);

        let items = list(&snap_dir).expect("list succeeds");
        assert_eq!(items.len(), 1);
        assert!(items[0].name.starts_with("my-host_"));
    }

    #[test]
    fn test_resolve_rejects_path_traversal() {
        let root = TestRoot::new("snapshot_traversal");
        let snap_dir = root.mkdir("snapshots");
        let outside = root.write("secret.json", "{}");

        let err_rel = resolve_snapshot_path(&snap_dir, Some("../secret.json"))
            .expect_err("relative traversal must fail");
        assert!(err_rel.contains("traversal"));

        let err_abs = resolve_snapshot_path(&snap_dir, outside.to_str())
            .expect_err("absolute outside path must fail");
        assert!(err_abs.contains("traversal"));
    }

    #[test]
    fn test_semantic_diff_detects_added_removed_changed() {
        let old = SystemReport {
            kernel: KernelReport {
                release: "6.8.0".into(),
                ..Default::default()
            },
            security: SecurityReport {
                aslr_level: Some(2),
                aslr: "full".into(),
                ..Default::default()
            },
            ports: vec![ListeningPort {
                protocol: PortProtocol::Tcp,
                local_addr: "127.0.0.1".into(),
                port: 631,
                exposure: PortExposure::Loopback,
                uid: 0,
                inode: 2,
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut new = old.clone();
        new.kernel.release = "6.11.0".into();
        new.storage.disks.push(DiskInfo {
            name: "nvme0n1".into(),
            size_bytes: 1_000_000,
            ..Default::default()
        });
        // Insert a lower-numbered port before 631; identity keying must NOT mutate port 631
        new.ports.insert(
            0,
            ListeningPort {
                protocol: PortProtocol::Tcp,
                local_addr: "0.0.0.0".into(),
                port: 22,
                exposure: PortExposure::Wildcard,
                uid: 0,
                inode: 1,
                ..Default::default()
            },
        );
        new.security.aslr_level = Some(0);
        new.security.aslr = "disabled".into();

        let diff = diff_reports("baseline.json", &old, &new);
        assert!(diff.changed_count >= 2);
        assert!(diff.added_count >= 2);
        assert!(diff
            .entries
            .iter()
            .any(|e| e.path == "kernel.release" && e.kind == DiffKind::Changed));
        assert!(diff
            .entries
            .iter()
            .any(|e| e.path.starts_with("ports.tcp:0.0.0.0:22") && e.kind == DiffKind::Added));
        assert!(!diff
            .entries
            .iter()
            .any(|e| e.path.contains("127.0.0.1:631")));
        assert!(diff
            .entries
            .iter()
            .any(|e| e.path.starts_with("disks.nvme0n1") && e.kind == DiffKind::Added));
    }

    #[test]
    fn test_diff_between_files_and_prune() {
        let root = TestRoot::new("snapshot_prune");
        let snap_dir = root.path().join("snapshots");

        let mut r1 = SystemReport::default();
        r1.os.hostname = "host".into();
        r1.kernel.release = "6.8.0".into();

        let mut r2 = r1.clone();
        r2.kernel.release = "6.9.0".into();

        let mut r3 = r2.clone();
        r3.kernel.release = "6.10.0".into();

        let p1 = save(&snap_dir, &r1).expect("save 1");
        let p2 = save(&snap_dir, &r2).expect("save 2");
        let _p3 = save(&snap_dir, &r3).expect("save 3");

        let diff = diff_between_files(
            &snap_dir,
            p1.file_name().unwrap().to_str().unwrap(),
            p2.file_name().unwrap().to_str().unwrap(),
        )
        .expect("two-file diff ok");
        assert_eq!(diff.target.as_deref(), p2.file_name().unwrap().to_str());
        assert!(diff
            .entries
            .iter()
            .any(|e| e.path == "kernel.release" && e.old_value.as_deref() == Some("6.8.0")));

        let removed = prune(&snap_dir, 2).expect("prune succeeds");
        assert_eq!(removed.len(), 1);
        assert_eq!(list(&snap_dir).expect("list").len(), 2);
    }
}
