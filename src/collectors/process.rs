use std::cmp::Reverse;
use std::fs;
use std::path::Path;

use crate::model::{ProcessSummary, TopCpuProcess, TopMemProcess};
use crate::sysfs::{read_trimmed, sorted_dir_entries};

fn get_hertz() -> f64 {
    unsafe {
        let tck = libc::sysconf(libc::_SC_CLK_TCK);
        if tck > 0 {
            tck as f64
        } else {
            100.0
        }
    }
}

struct ProcInfo {
    pid: u32,
    state: String,
    utime: u64,
    stime: u64,
    starttime: u64,
    vm_rss: u64,
    cmdline: String,
}

/// Parse `/proc/<pid>/stat` content into `(pid, comm, state, utime, stime, starttime)`.
pub fn parse_stat_str(content: &str) -> Option<(u32, String, String, u64, u64, u64)> {
    let close_paren = content.rfind(')')?;
    let open_paren = content.find('(')?;
    if close_paren <= open_paren {
        return None;
    }

    let pid: u32 = content[..open_paren].trim().parse().ok()?;
    let comm = content[open_paren + 1..close_paren].to_string();

    let rest = content[close_paren + 1..].trim();
    let tokens: Vec<&str> = rest.split_whitespace().collect();
    if tokens.len() < 20 {
        return None;
    }

    let state = tokens[0].to_string();
    let utime: u64 = tokens[11].parse().unwrap_or(0);
    let stime: u64 = tokens[12].parse().unwrap_or(0);
    let starttime: u64 = tokens[19].parse().unwrap_or(0);

    Some((pid, comm, state, utime, stime, starttime))
}

fn parse_vm_rss_kb(status_path: &Path) -> u64 {
    let content = fs::read_to_string(status_path).unwrap_or_default();
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("VmRSS:") {
            if let Some(kb) = val.split_whitespace().next() {
                return kb.parse().unwrap_or(0);
            }
        }
    }
    0
}

fn read_cmdline(path: &Path) -> String {
    let data = fs::read(path).unwrap_or_default();
    if data.is_empty() {
        return String::new();
    }
    String::from_utf8_lossy(&data)
        .replace('\0', " ")
        .trim()
        .to_string()
}

fn read_uptime(proc_root: &Path) -> f64 {
    read_trimmed(&proc_root.join("uptime"))
        .and_then(|s| s.split_whitespace().next()?.parse().ok())
        .unwrap_or(0.0)
}

fn read_total_memory_kb(proc_root: &Path) -> u64 {
    let content = fs::read_to_string(proc_root.join("meminfo")).unwrap_or_default();
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("MemTotal:") {
            if let Some(kb) = val.split_whitespace().next() {
                return kb.parse().unwrap_or(0);
            }
        }
    }
    0
}

/// Collect process counts and top CPU/RSS consumers under `proc_root`.
pub fn collect_from(proc_root: &Path) -> Result<ProcessSummary, String> {
    if !proc_root.is_dir() {
        return Err(format!("cannot read {}", proc_root.display()));
    }

    let pid_dirs = sorted_dir_entries(proc_root, |name, path| {
        path.is_dir() && !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit())
    });

    let uptime = read_uptime(proc_root);
    let total_mem_kb = read_total_memory_kb(proc_root);
    let mut processes: Vec<ProcInfo> = Vec::with_capacity(pid_dirs.len());

    for proc_path in pid_dirs {
        let stat_content = match fs::read_to_string(proc_path.join("stat")) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let Some((pid, comm, state, utime, stime, starttime)) = parse_stat_str(&stat_content)
        else {
            continue;
        };
        if pid == 0 {
            continue;
        }

        let vm_rss = parse_vm_rss_kb(&proc_path.join("status"));
        let cmdline = read_cmdline(&proc_path.join("cmdline"));
        let display_cmd = if cmdline.is_empty() {
            format!("[{comm}]")
        } else {
            let mut chars = cmdline.chars();
            let prefix: String = chars.by_ref().take(54).collect();
            if chars.next().is_some() {
                format!("{prefix}…")
            } else {
                cmdline
            }
        };

        processes.push(ProcInfo {
            pid,
            state,
            utime,
            stime,
            starttime,
            vm_rss,
            cmdline: display_cmd,
        });
    }

    let mut summary = ProcessSummary {
        total: processes.len(),
        ..Default::default()
    };

    for p in &processes {
        match p.state.as_str() {
            "R" => summary.running += 1,
            "S" | "D" => summary.sleeping += 1,
            "I" => summary.idle += 1,
            "Z" => summary.zombie += 1,
            "T" | "t" => summary.stopped += 1,
            _ => {}
        }
    }

    let hertz = get_hertz();
    let mut with_cpu: Vec<TopCpuProcess> = processes
        .iter()
        .map(|p| {
            let total_time = (p.utime + p.stime) as f64 / hertz;
            let runtime = uptime - p.starttime as f64 / hertz;
            let cpu_percent = if runtime > 0.0 {
                ((total_time / runtime) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let mem_percent = if total_mem_kb > 0 {
                ((p.vm_rss as f64 / total_mem_kb as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            TopCpuProcess {
                pid: p.pid,
                cpu_percent,
                mem_percent,
                command: p.cmdline.clone(),
            }
        })
        .collect();

    with_cpu.sort_by(|a, b| {
        b.cpu_percent
            .partial_cmp(&a.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    with_cpu.truncate(10);
    summary.top_cpu = with_cpu;

    let mut by_rss: Vec<&ProcInfo> = processes.iter().filter(|p| p.vm_rss > 0).collect();
    by_rss.sort_by_key(|p| Reverse(p.vm_rss));
    summary.top_mem = by_rss
        .into_iter()
        .take(10)
        .map(|p| TopMemProcess {
            pid: p.pid,
            rss_kb: p.vm_rss,
            command: p.cmdline.clone(),
        })
        .collect();

    Ok(summary)
}

/// Collect process summary and top consumers from `/proc`.
pub fn collect() -> Result<ProcessSummary, String> {
    collect_from(Path::new("/proc"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_parse_stat_str() {
        let content =
            "1234 (bash) S 100 1234 100 0 -1 4194304 123 0 0 0 10 20 0 0 20 0 1 0 5000 12345 100";
        let (pid, comm, state, utime, stime, starttime) =
            parse_stat_str(content).expect("valid stat line");
        assert_eq!(pid, 1234);
        assert_eq!(comm, "bash");
        assert_eq!(state, "S");
        assert_eq!(utime, 10);
        assert_eq!(stime, 20);
        assert_eq!(starttime, 5000);
    }

    #[test]
    fn test_parse_stat_with_spaces_in_comm() {
        let content = "5678 (Web Content) R 100 5678 100 0 -1 4194304 123 0 0 0 15 25 0 0 20 0 1 0 6000 12345 100";
        let (pid, comm, state, utime, stime, starttime) =
            parse_stat_str(content).expect("valid stat line with space in comm");
        assert_eq!(pid, 5678);
        assert_eq!(comm, "Web Content");
        assert_eq!(state, "R");
        assert_eq!(utime, 15);
        assert_eq!(stime, 25);
        assert_eq!(starttime, 6000);
    }

    #[test]
    fn test_collect_processes_from_synthetic_proc() {
        let root = TestRoot::new("process");
        root.write("uptime", "1000.0 900.0\n");
        root.write("meminfo", "MemTotal:       1000000 kB\n");

        // Running process with cmdline and 200MB RSS
        root.write(
            "100/stat",
            "100 (worker) R 1 100 1 0 -1 0 0 0 0 0 500 500 0 0 20 0 1 0 0 0 0",
        );
        root.write("100/status", "Name:\tworker\nVmRSS:\t  200000 kB\n");
        root.write("100/cmdline", "/usr/bin/worker\0--fast\0");

        // Zombie process with empty cmdline
        root.write(
            "200/stat",
            "200 (defunct_task) Z 1 200 1 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 100 0 0",
        );
        root.write("200/status", "Name:\tdefunct_task\n");
        root.write("200/cmdline", "");

        // Idle kernel thread
        root.write(
            "300/stat",
            "300 (kworker/0:0) I 2 0 0 0 -1 0 0 0 0 0 0 0 0 0 20 0 1 0 10 0 0",
        );
        root.write("300/status", "Name:\tkworker/0:0\n");
        root.write("300/cmdline", "");

        let summary = collect_from(root.path()).expect("process collection succeeds");
        assert_eq!(summary.total, 3);
        assert_eq!(summary.running, 1);
        assert_eq!(summary.zombie, 1);
        assert_eq!(summary.idle, 1);
        assert_eq!(summary.sleeping, 0);

        assert_eq!(summary.top_cpu[0].pid, 100);
        assert_eq!(summary.top_cpu[0].command, "/usr/bin/worker --fast");
        assert_eq!(summary.top_cpu[1].command, "[defunct_task]");

        assert_eq!(summary.top_mem.len(), 1);
        assert_eq!(summary.top_mem[0].pid, 100);
        assert_eq!(summary.top_mem[0].rss_kb, 200000);
    }
}
