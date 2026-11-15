use std::fs;
use std::thread;
use std::time::Duration;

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
    let idle = fields[3] + fields[4]; // idle + iowait
    Some((total, idle))
}

fn read_proc_stat() -> String {
    fs::read_to_string("/proc/stat").unwrap_or_default()
}

pub fn calculate_usage(prev_total: u64, prev_idle: u64, total: u64, idle: u64) -> u64 {
    let total_delta = total.wrapping_sub(prev_total);
    let idle_delta = idle.wrapping_sub(prev_idle);

    if total_delta > 0 {
        let active_delta = total_delta.saturating_sub(idle_delta);
        let usage = (active_delta * 100) / total_delta;
        usage.min(100)
    } else {
        0
    }
}

pub fn collect() -> Result<(), String> {
    let stat1 = read_proc_stat();
    let first = stat1.lines().next().ok_or("empty /proc/stat")?;
    let (prev_total, prev_idle) = parse_stat_line(first).ok_or("failed to parse /proc/stat")?;

    thread::sleep(Duration::from_millis(30));

    let stat2 = read_proc_stat();
    let second = stat2.lines().next().ok_or("empty /proc/stat")?;
    let (total, idle) = parse_stat_line(second).ok_or("failed to parse /proc/stat")?;

    let usage = calculate_usage(prev_total, prev_idle, total, idle);
    println!("cpu.usage_percent={usage}");

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_stat_line() {
        let line = "cpu  10132153 290696 4084349 210679774 20562 34022 612937 0 0 0";
        let parsed = parse_stat_line(line);
        assert!(parsed.is_some());
        let (total, idle) = parsed.unwrap();
        assert_eq!(idle, 210679774 + 20562);
        assert!(total > idle);
    }

    #[test]
    fn test_calculate_usage_normal() {
        // 100 total ticks, 20 idle ticks -> 80% usage
        let usage = calculate_usage(1000, 500, 1100, 520);
        assert_eq!(usage, 80);
    }

    #[test]
    fn test_calculate_usage_underflow_protection() {
        // idle_delta > total_delta (anomalous counter drift)
        let usage = calculate_usage(1000, 500, 1050, 600);
        assert_eq!(usage, 0);
    }
}
