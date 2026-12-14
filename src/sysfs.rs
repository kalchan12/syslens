use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Read a sysfs/procfs file and return its trimmed content if readable and non-empty.
pub fn read_trimmed(path: &Path) -> Option<String> {
    let raw = fs::read_to_string(path).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Read a sysfs/procfs file and parse it as `u64`.
pub fn read_u64(path: &Path) -> Option<u64> {
    read_trimmed(path)?.parse().ok()
}

/// Read a sysfs/procfs file and parse it as `i64`.
pub fn read_i64(path: &Path) -> Option<i64> {
    read_trimmed(path)?.parse().ok()
}

/// Read a sysfs/procfs file and parse it as `u32`.
pub fn read_u32(path: &Path) -> Option<u32> {
    read_trimmed(path)?.parse().ok()
}

/// List immediate entries in `dir` whose file names pass `predicate`, sorted lexicographically.
pub fn sorted_dir_entries<F>(dir: &Path, mut predicate: F) -> Vec<PathBuf>
where
    F: FnMut(&str, &Path) -> bool,
{
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            let name = e.file_name();
            let name_str = name.to_str()?;
            if predicate(name_str, &path) {
                Some(path)
            } else {
                None
            }
        })
        .collect();

    paths.sort();
    paths
}

/// Read a `KEY=VALUE` field from a sysfs `uevent` file.
pub fn read_uevent_field(path: &Path, key: &str) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    let prefix = format!("{key}=");
    for line in content.lines() {
        if let Some(val) = line.strip_prefix(&prefix) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Lookup database for `pci.ids` and `usb.ids` hardware ID tables.
#[derive(Debug, Default)]
pub struct IdsDb {
    vendors: HashMap<u16, (String, HashMap<u16, String>)>,
}

impl IdsDb {
    /// Load and parse the first existing IDs database from `paths`.
    pub fn load(paths: &[&Path]) -> Self {
        let mut db = Self::default();
        for path in paths {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    db.parse(&content);
                }
                break;
            }
        }
        db
    }

    /// Parse `pci.ids` / `usb.ids` text content into vendor and device maps.
    pub fn parse(&mut self, content: &str) {
        let mut current_vendor: Option<u16> = None;

        for line in content.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if !line.starts_with('\t') {
                if let Some((id_str, name)) = line.split_once(|c: char| c.is_whitespace()) {
                    if let Ok(vid) = u16::from_str_radix(id_str, 16) {
                        let name = name.trim().to_string();
                        if !name.is_empty() {
                            self.vendors.insert(vid, (name, HashMap::new()));
                            current_vendor = Some(vid);
                        }
                    } else {
                        current_vendor = None;
                    }
                }
            } else if !line.starts_with("\t\t") {
                if let Some(vid) = current_vendor {
                    let trimmed = line.trim_start_matches('\t');
                    if let Some((id_str, name)) = trimmed.split_once(|c: char| c.is_whitespace()) {
                        if let Ok(did) = u16::from_str_radix(id_str, 16) {
                            let name = name.trim().to_string();
                            if !name.is_empty() {
                                if let Some((_, devices)) = self.vendors.get_mut(&vid) {
                                    devices.insert(did, name);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// Look up `(vendor_name, device_name)` for a 16-bit `(vendor_id, device_id)` pair.
    pub fn lookup(&self, vendor_id: u16, device_id: u16) -> (Option<&str>, Option<&str>) {
        let vname = self.vendors.get(&vendor_id).map(|(name, _)| name.as_str());
        let dname = self
            .vendors
            .get(&vendor_id)
            .and_then(|(_, devices)| devices.get(&device_id))
            .map(|s| s.as_str());
        (vname, dname)
    }
}

/// Read the driver chip name from `<hwmon>/name`, falling back to the directory name.
pub fn hwmon_chip_name(hw_dir: &Path) -> String {
    if let Some(driver) = read_trimmed(&hw_dir.join("name")) {
        return driver;
    }
    hw_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("hwmon")
        .to_string()
}

/// Format a byte count using binary IEC units (`KiB`, `MiB`, `GiB`, `TiB`).
pub fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = KIB * 1024;
    const GIB: u64 = MIB * 1024;
    const TIB: u64 = GIB * 1024;

    let (unit_val, suffix) = if bytes >= TIB {
        (TIB, "TiB")
    } else if bytes >= GIB {
        (GIB, "GiB")
    } else if bytes >= MIB {
        (MIB, "MiB")
    } else if bytes >= KIB {
        (KIB, "KiB")
    } else {
        return format!("{bytes} B");
    };

    let whole = bytes / unit_val;
    let frac = ((bytes % unit_val) as u128 * 100 / unit_val as u128) as u64;
    format!("{whole}.{frac:02} {suffix}")
}

/// Format a byte count using compact binary suffixes (`K`, `M`, `G`, `T`).
pub fn format_bytes_short(bytes: u64) -> String {
    format_bytes(bytes)
        .replace(" TiB", "T")
        .replace(" GiB", "G")
        .replace(" MiB", "M")
        .replace(" KiB", "K")
        .replace(" B", "B")
}

/// Compute a saturating integer percentage clamped to `0..=100`.
pub fn saturating_pct(numerator: u64, denominator: u64) -> u8 {
    if denominator == 0 {
        return 0;
    }
    let pct = ((numerator as f64 / denominator as f64) * 100.0).round();
    pct.clamp(0.0, 100.0) as u8
}

/// Compute a wrapping counter delta safely, guarding against counter underflow.
pub fn saturating_counter_delta(current: u64, previous: u64) -> u64 {
    current.saturating_sub(previous)
}

#[cfg(test)]
pub(crate) mod test_util {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Temporary directory root for deterministic synthetic sysfs/procfs unit tests.
    pub struct TestRoot {
        root: PathBuf,
    }

    impl TestRoot {
        pub fn new(prefix: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let pid = std::process::id();
            let root = std::env::temp_dir().join(format!("syslens_test_{prefix}_{pid}_{id}"));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).expect("failed to create synthetic test root");
            Self { root }
        }

        pub fn path(&self) -> &Path {
            &self.root
        }

        pub fn mkdir(&self, rel: &str) -> PathBuf {
            let full = self.root.join(rel);
            fs::create_dir_all(&full).expect("failed to create synthetic directory");
            full
        }

        pub fn write(&self, rel: &str, content: &str) -> PathBuf {
            let full = self.root.join(rel);
            if let Some(parent) = full.parent() {
                fs::create_dir_all(parent).expect("failed to create parent directory");
            }
            fs::write(&full, content).expect("failed to write synthetic file");
            full
        }
    }

    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::TestRoot;
    use super::*;

    #[test]
    fn test_read_helpers() {
        let root = TestRoot::new("sysfs");
        let p_str = root.write("str_val", "  hello world \n");
        let p_empty = root.write("empty_val", "   \n");
        let p_num = root.write("num_val", "42000\n");
        let p_neg = root.write("neg_val", "-5200\n");
        let missing = root.path().join("does_not_exist");

        assert_eq!(read_trimmed(&p_str).as_deref(), Some("hello world"));
        assert_eq!(read_trimmed(&p_empty), None);
        assert_eq!(read_trimmed(&missing), None);

        assert_eq!(read_u64(&p_num), Some(42000));
        assert_eq!(read_u32(&p_num), Some(42000));
        assert_eq!(read_i64(&p_neg), Some(-5200));
        assert_eq!(read_u64(&p_neg), None);
    }

    #[test]
    fn test_format_bytes_variants() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(1024), "1.00 KiB");
        assert_eq!(format_bytes(1048576), "1.00 MiB");
        assert_eq!(format_bytes(1073741824), "1.00 GiB");
        assert_eq!(format_bytes(1099511627776), "1.00 TiB");

        assert_eq!(format_bytes_short(1073741824), "1.00G");
        assert_eq!(format_bytes_short(10485760), "10.00M");
        assert_eq!(format_bytes_short(500), "500B");
    }

    #[test]
    fn test_saturating_math() {
        assert_eq!(saturating_pct(0, 0), 0);
        assert_eq!(saturating_pct(150, 100), 100);
        assert_eq!(saturating_pct(50, 200), 25);
        assert_eq!(saturating_counter_delta(100, 120), 0);
        assert_eq!(saturating_counter_delta(150, 120), 30);
    }
}
