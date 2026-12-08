use std::fs;
use std::path::Path;

use crate::model::MemoryReport;
use crate::sysfs::{format_bytes_short, saturating_pct};

/// Collect RAM and swap metrics from `<proc_root>/meminfo`.
pub fn collect_from(proc_root: &Path) -> Result<MemoryReport, String> {
    let content = fs::read_to_string(proc_root.join("meminfo"))
        .map_err(|e| format!("failed to read meminfo: {e}"))?;

    let mut report = MemoryReport::default();
    let mut saw_available = false;

    for line in content.lines() {
        let Some((key, rest)) = line.split_once(':') else {
            continue;
        };
        let Some(kb) = rest
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
        else {
            continue;
        };

        match key.trim() {
            "MemTotal" => report.total_kb = kb,
            "MemFree" => report.free_kb = kb,
            "MemAvailable" => {
                report.available_kb = kb;
                saw_available = true;
            }
            "Buffers" => report.buffers_kb = kb,
            "Cached" => report.cached_kb = kb,
            "Shmem" => report.shared_kb = kb,
            "SwapTotal" => report.swap_total_kb = kb,
            "SwapFree" => report.swap_free_kb = kb,
            _ => {}
        }
    }

    if !saw_available {
        report.available_kb = report
            .free_kb
            .saturating_add(report.buffers_kb)
            .saturating_add(report.cached_kb);
    }

    report.used_kb = report.total_kb.saturating_sub(report.available_kb);
    report.swap_used_kb = report.swap_total_kb.saturating_sub(report.swap_free_kb);
    report.use_percent = saturating_pct(report.used_kb, report.total_kb);
    report.swap_use_percent = saturating_pct(report.swap_used_kb, report.swap_total_kb);
    report.human = format!(
        "{}/{}",
        format_bytes_short(report.used_kb.saturating_mul(1024)),
        format_bytes_short(report.total_kb.saturating_mul(1024))
    );

    Ok(report)
}

/// Collect RAM and swap metrics from `/proc/meminfo`.
pub fn collect() -> Result<MemoryReport, String> {
    collect_from(Path::new("/proc"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_memory_from_synthetic_proc() {
        let root = TestRoot::new("memory");
        root.write(
            "meminfo",
            "\
MemTotal:       16777216 kB
MemFree:         2097152 kB
MemAvailable:    8388608 kB
Buffers:          524288 kB
Cached:          4194304 kB
SwapTotal:       4194304 kB
SwapFree:        3145728 kB
Shmem:            262144 kB
",
        );

        let mem = collect_from(root.path()).expect("memory collect succeeds");
        assert_eq!(mem.total_kb, 16_777_216);
        assert_eq!(mem.available_kb, 8_388_608);
        assert_eq!(mem.used_kb, 8_388_608);
        assert_eq!(mem.use_percent, 50);
        assert_eq!(mem.swap_used_kb, 1_048_576);
        assert_eq!(mem.swap_use_percent, 25);
        assert_eq!(mem.human, "8.00G/16.00G");
    }
}
