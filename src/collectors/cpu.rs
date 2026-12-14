use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::model::CpuReport;
use crate::sysfs::{read_trimmed, read_u64, sorted_dir_entries};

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

fn parse_cpuinfo(content: &str, report: &mut CpuReport) {
    let mut logical = 0usize;
    let mut current_phys_id: Option<String> = None;
    let mut current_core_id: Option<String> = None;
    let mut unique_cores: HashSet<(String, String)> = HashSet::new();

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if let (Some(pid), Some(cid)) = (current_phys_id.take(), current_core_id.take()) {
                unique_cores.insert((pid, cid));
            }
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once(':') else {
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();

        match key {
            "processor" => logical += 1,
            "model name" | "Model" | "Hardware" if report.model.is_none() => {
                report.model = Some(val.to_string())
            }
            "vendor_id" if report.vendor.is_none() => report.vendor = Some(val.to_string()),
            "CPU implementer" if report.vendor.is_none() => {
                let mapped = match val {
                    "0x41" => "ARM",
                    "0x51" => "Qualcomm",
                    "0x61" => "Apple",
                    _ => val,
                };
                report.vendor = Some(mapped.to_string());
            }
            "cache size" if report.cache_size.is_none() => {
                report.cache_size = Some(val.to_string())
            }
            "cpu MHz" if report.mhz.is_none() => {
                if let Ok(mhz) = val.parse::<f64>() {
                    report.mhz = Some(mhz.round() as u64);
                }
            }
            "flags" | "Features" if report.flags.is_empty() => {
                report.flags = val.split_whitespace().map(str::to_string).collect();
            }
            "physical id" => current_phys_id = Some(val.to_string()),
            "core id" => current_core_id = Some(val.to_string()),
            _ => {}
        }
    }
    if let (Some(pid), Some(cid)) = (current_phys_id, current_core_id) {
        unique_cores.insert((pid, cid));
    }

    report.logical_cores = logical;
    report.physical_cores = if unique_cores.is_empty() {
        logical
    } else {
        unique_cores.len()
    };
}

fn collect_cpufreq_meta(sys_root: &Path, report: &mut CpuReport) {
    let cpu_dir = sys_root.join("devices/system/cpu");
    let mut cpu_dirs = sorted_dir_entries(&cpu_dir, |name, path| {
        path.is_dir()
            && name
                .strip_prefix("cpu")
                .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    });

    cpu_dirs.sort_by_key(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .and_then(|s| s.strip_prefix("cpu"))
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(u32::MAX)
    });

    report.per_core_mhz = cpu_dirs
        .iter()
        .filter_map(|dir| read_u64(&dir.join("cpufreq/scaling_cur_freq")).map(|khz| khz / 1000))
        .collect();

    if let Some(first) = cpu_dirs.first() {
        let cf = first.join("cpufreq");
        report.min_mhz = read_u64(&cf.join("cpuinfo_min_freq")).map(|k| k / 1000);
        report.max_mhz = read_u64(&cf.join("cpuinfo_max_freq")).map(|k| k / 1000);
        report.governor = read_trimmed(&cf.join("scaling_governor"));
        report.scaling_driver = read_trimmed(&cf.join("scaling_driver"));
    }
}

fn read_loadavg(proc_root: &Path) -> (f64, f64, f64) {
    let Some(raw) = read_trimmed(&proc_root.join("loadavg")) else {
        return (0.0, 0.0, 0.0);
    };
    let mut parts = raw.split_whitespace();
    let l1 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l5 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    let l15 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    (l1, l5, l15)
}

/// Collect CPU topology, frequencies, flags, and load averages without sleeping,
/// optionally computing usage percentage against an earlier [`read_cpu_sample`].
pub fn collect_with_prev_sample(
    sys_root: &Path,
    proc_root: &Path,
    prev_sample: Option<(u64, u64)>,
) -> Result<CpuReport, String> {
    let mut report = CpuReport::default();

    if let Ok(cpuinfo) = fs::read_to_string(proc_root.join("cpuinfo")) {
        parse_cpuinfo(&cpuinfo, &mut report);
    }

    collect_cpufreq_meta(sys_root, &mut report);
    if report.mhz.is_none() && !report.per_core_mhz.is_empty() {
        report.mhz = Some(report.per_core_mhz[0]);
    }

    let (l1, l5, l15) = read_loadavg(proc_root);
    report.load_avg_1m = l1;
    report.load_avg_5m = l5;
    report.load_avg_15m = l15;

    if let Some((prev_total, prev_idle)) = prev_sample {
        let (total, idle) = read_cpu_sample(proc_root)?;
        report.usage_percent = Some(calculate_usage(prev_total, prev_idle, total, idle));
    }

    Ok(report)
}

/// Collect CPU topology, frequencies, flags, load averages, and optional usage sampling.
pub fn collect_from(
    sys_root: &Path,
    proc_root: &Path,
    sample_delay: Option<Duration>,
) -> Result<CpuReport, String> {
    let prev = match sample_delay {
        Some(delay) => {
            let sample = read_cpu_sample(proc_root)?;
            if !delay.is_zero() {
                thread::sleep(delay);
            }
            Some(sample)
        }
        None => None,
    };

    collect_with_prev_sample(sys_root, proc_root, prev)
}

/// Collect full CPU details from `/sys` and `/proc` (including 30ms usage sampling).
pub fn collect() -> Result<CpuReport, String> {
    collect_from(
        Path::new("/sys"),
        Path::new("/proc"),
        Some(Duration::from_millis(30)),
    )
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
    fn test_collect_cpu_from_synthetic_roots() {
        let root = TestRoot::new("cpu_full");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");

        root.write(
            "proc/stat",
            "cpu  100 0 0 900 0 0 0 0 0 0\ncpu0 50 0 0 450 0 0 0 0 0 0\n",
        );
        root.write("proc/loadavg", "0.42 0.35 0.28 1/200 1234\n");
        root.write(
            "proc/cpuinfo",
            "\
processor\t: 0
vendor_id\t: GenuineIntel
model name\t: Intel(R) Core(TM) i7-12700H
cpu MHz\t\t: 2300.500
cache size\t: 24576 KB
physical id\t: 0
core id\t\t: 0
flags\t\t: fpu vme sse avx2 vmx

processor\t: 1
vendor_id\t: GenuineIntel
model name\t: Intel(R) Core(TM) i7-12700H
cpu MHz\t\t: 2400.000
cache size\t: 24576 KB
physical id\t: 0
core id\t\t: 0
flags\t\t: fpu vme sse avx2 vmx
",
        );
        root.write(
            "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
            "2300000\n",
        );
        root.write(
            "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq",
            "400000\n",
        );
        root.write(
            "sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq",
            "4700000\n",
        );
        root.write(
            "sys/devices/system/cpu/cpu0/cpufreq/scaling_governor",
            "powersave\n",
        );
        root.write(
            "sys/devices/system/cpu/cpu0/cpufreq/scaling_driver",
            "intel_pstate\n",
        );
        root.write(
            "sys/devices/system/cpu/cpu1/cpufreq/scaling_cur_freq",
            "2400000\n",
        );

        let report =
            collect_from(&sys_root, &proc_root, Some(Duration::ZERO)).expect("cpu collect ok");
        assert_eq!(report.model.as_deref(), Some("Intel(R) Core(TM) i7-12700H"));
        assert_eq!(report.vendor.as_deref(), Some("GenuineIntel"));
        assert_eq!(report.logical_cores, 2);
        assert_eq!(report.physical_cores, 1);
        assert_eq!(report.per_core_mhz, vec![2300, 2400]);
        assert_eq!(report.min_mhz, Some(400));
        assert_eq!(report.max_mhz, Some(4700));
        assert_eq!(report.governor.as_deref(), Some("powersave"));
        assert_eq!(report.scaling_driver.as_deref(), Some("intel_pstate"));
        assert!((report.load_avg_1m - 0.42).abs() < f64::EPSILON);
        assert_eq!(report.flags, vec!["fpu", "vme", "sse", "avx2", "vmx"]);
        assert_eq!(report.usage_percent, Some(0));
    }
}
