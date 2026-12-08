use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::model::CpuReport;

/// Parse the aggregate `cpu` line of `/proc/stat` into `(total_ticks, idle_ticks)`.
pub fn parse_stat_line(line: &str) -> Option<(u64, u64)> {
    let fields: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .take(8)
        .map(|s| s.parse().unwrap_or(0))
        .collect();

    if fields.len() < 8 {
        return None;
    }

    let total: u64 = fields.iter().sum();
    let idle = fields[3].saturating_add(fields[4]); // idle + iowait
    Some((total, idle))
}

/// Compute CPU usage percentage in `0..=100` from two `/proc/stat` counter snapshots.
pub fn calculate_usage(prev_total: u64, prev_idle: u64, total: u64, idle: u64) -> u8 {
    let total_delta = total.wrapping_sub(prev_total);
    let idle_delta = idle.wrapping_sub(prev_idle);

    if total_delta == 0 {
        return 0;
    }

    let active_delta = total_delta.saturating_sub(idle_delta);
    let usage = (active_delta.saturating_mul(100)) / total_delta;
    usage.min(100) as u8
}

/// Read the first aggregate CPU sample from `<proc_root>/stat`.
pub fn read_cpu_sample(proc_root: &Path) -> Result<(u64, u64), String> {
    let stat_path = proc_root.join("stat");
    let content = fs::read_to_string(&stat_path)
        .map_err(|e| format!("failed to read {}: {e}", stat_path.display()))?;
    let first = content
        .lines()
        .next()
        .ok_or_else(|| format!("empty {}", stat_path.display()))?;
    parse_stat_line(first).ok_or_else(|| format!("failed to parse {}", stat_path.display()))
}

/// Sample CPU usage from `<proc_root>/stat` over `sample_delay`.
pub fn collect_from(proc_root: &Path, sample_delay: Duration) -> Result<CpuReport, String> {
    let (prev_total, prev_idle) = read_cpu_sample(proc_root)?;
    if !sample_delay.is_zero() {
        thread::sleep(sample_delay);
    }
    let (total, idle) = read_cpu_sample(proc_root)?;
    let usage = calculate_usage(prev_total, prev_idle, total, idle);
    Ok(CpuReport {
        usage_percent: Some(usage),
    })
}

/// Collect CPU usage from `/proc` with a 30ms sampling interval.
pub fn collect() -> Result<CpuReport, String> {
    collect_from(Path::new("/proc"), Duration::from_millis(30))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_parse_stat_line() {
        let line = "cpu  10132153 290696 4084349 210679774 20562 34022 612937 0 0 0";
        let (total, idle) = parse_stat_line(line).expect("valid stat line");
        assert_eq!(idle, 210679774 + 20562);
        assert!(total > idle);
    }

    #[test]
    fn test_calculate_usage_normal() {
        assert_eq!(calculate_usage(1000, 500, 1100, 520), 80);
    }

    #[test]
    fn test_calculate_usage_underflow_protection() {
        assert_eq!(calculate_usage(1000, 500, 1050, 600), 0);
    }

    #[test]
    fn test_read_cpu_sample_and_collect_from_synthetic_proc() {
        let root = TestRoot::new("cpu");
        root.write(
            "stat",
            "cpu  100 0 0 900 0 0 0 0 0 0\ncpu0 50 0 0 450 0 0 0 0 0 0\n",
        );

        let (total, idle) = read_cpu_sample(root.path()).expect("should read synthetic stat");
        assert_eq!(total, 1000);
        assert_eq!(idle, 900);

        let report = collect_from(root.path(), Duration::ZERO).expect("collect_from works");
        assert_eq!(report.usage_percent, Some(0));
    }
}
