use std::ffi::CStr;
use std::fs;
use std::path::Path;

use crate::model::{KernelReport, OsReport};
use crate::sysfs::read_trimmed;

struct UnameInfo {
    sysname: String,
    nodename: String,
    release: String,
    version: String,
    machine: String,
}

fn read_uname() -> UnameInfo {
    unsafe {
        let mut uts: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut uts) == 0 {
            let to_str = |buf: &[libc::c_char]| -> String {
                CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned()
            };
            UnameInfo {
                sysname: to_str(&uts.sysname),
                nodename: to_str(&uts.nodename),
                release: to_str(&uts.release),
                version: to_str(&uts.version),
                machine: to_str(&uts.machine),
            }
        } else {
            UnameInfo {
                sysname: "Linux".into(),
                nodename: String::new(),
                release: String::new(),
                version: String::new(),
                machine: String::new(),
            }
        }
    }
}

fn unquote(val: &str) -> String {
    let trimmed = val.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_os_release(etc_root: &Path, report: &mut OsReport) {
    if let Ok(content) = fs::read_to_string(etc_root.join("os-release")) {
        for line in content.lines() {
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let v = unquote(val);
            match key.trim() {
                "ID" => report.id = Some(v),
                "ID_LIKE" => report.id_like = Some(v),
                "PRETTY_NAME" => report.pretty_name = Some(v),
                "VERSION_ID" => report.version_id = Some(v),
                "VERSION_CODENAME" => report.codename = Some(v),
                "HOME_URL" => report.home_url = Some(v),
                _ => {}
            }
        }
        return;
    }

    if let Ok(content) = fs::read_to_string(etc_root.join("lsb-release")) {
        for line in content.lines() {
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let v = unquote(val);
            match key.trim() {
                "DISTRIB_ID" => report.id = Some(v),
                "DISTRIB_RELEASE" => report.version_id = Some(v),
                "DISTRIB_CODENAME" => report.codename = Some(v),
                "DISTRIB_DESCRIPTION" => report.pretty_name = Some(v),
                _ => {}
            }
        }
    }
}

/// Format an integer uptime in seconds as `"Xd Yh Zm Ws"`.
pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86400;
    let hours = (secs % 86400) / 3600;
    let mins = (secs % 3600) / 60;
    let rem_secs = secs % 60;
    format!("{days}d {hours}h {mins}m {rem_secs}s")
}

fn read_uptime_seconds(proc_root: &Path) -> u64 {
    read_trimmed(&proc_root.join("uptime"))
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .map(|f| f.max(0.0) as u64)
        .unwrap_or(0)
}

fn read_boot_time(proc_root: &Path) -> Option<u64> {
    let content = fs::read_to_string(proc_root.join("stat")).ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("btime ") {
            if let Ok(ts) = rest.trim().parse::<u64>() {
                return Some(ts);
            }
        }
    }
    None
}

/// Collect OS release, environment, kernel, module count, and uptime from `etc_root` and `proc_root`.
pub fn collect_from(etc_root: &Path, proc_root: &Path) -> Result<(OsReport, KernelReport), String> {
    let uname = read_uname();

    let mut os = OsReport {
        hostname: uname.nodename,
        arch: uname.machine.clone(),
        user: std::env::var("USER").ok().filter(|s| !s.is_empty()),
        shell: std::env::var("SHELL")
            .ok()
            .and_then(|s| Path::new(&s).file_name()?.to_str().map(str::to_string)),
        desktop: std::env::var("XDG_CURRENT_DESKTOP")
            .ok()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                std::env::var("DESKTOP_SESSION")
                    .ok()
                    .filter(|s| !s.is_empty())
            }),
        term: std::env::var("TERM").ok().filter(|s| !s.is_empty()),
        ..Default::default()
    };
    parse_os_release(etc_root, &mut os);

    let loaded_modules = fs::read_to_string(proc_root.join("modules"))
        .map(|c| c.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let uptime_seconds = read_uptime_seconds(proc_root);

    let kernel = KernelReport {
        name: uname.sysname,
        release: uname.release,
        version: uname.version,
        machine: uname.machine,
        cmdline: read_trimmed(&proc_root.join("cmdline")),
        loaded_modules,
        uptime_seconds,
        uptime_display: format_uptime(uptime_seconds),
        boot_time_epoch: read_boot_time(proc_root),
    };

    Ok((os, kernel))
}

/// Collect OS and kernel telemetry from `/etc` and `/proc`.
pub fn collect() -> Result<(OsReport, KernelReport), String> {
    collect_from(Path::new("/etc"), Path::new("/proc"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_os_and_kernel_from_synthetic_roots() {
        let root = TestRoot::new("os_kernel");
        let etc_root = root.mkdir("etc");
        let proc_root = root.mkdir("proc");

        root.write(
            "etc/os-release",
            "ID=ubuntu\nID_LIKE=debian\nPRETTY_NAME=\"Ubuntu 24.04 LTS\"\nVERSION_ID=\"24.04\"\nVERSION_CODENAME=noble\n",
        );
        root.write("proc/cmdline", "BOOT_IMAGE=/vmlinuz root=UUID=1234 quiet\n");
        root.write("proc/modules", "amdgpu 123 0\nnvme 456 1\n");
        root.write("proc/uptime", "90061.42 180000.00\n");
        root.write("proc/stat", "cpu 1 2 3\nbtime 1700000000\n");

        let (os, kernel) = collect_from(&etc_root, &proc_root).expect("os_kernel collect ok");
        assert_eq!(os.id.as_deref(), Some("ubuntu"));
        assert_eq!(os.pretty_name.as_deref(), Some("Ubuntu 24.04 LTS"));
        assert_eq!(os.codename.as_deref(), Some("noble"));

        assert_eq!(kernel.loaded_modules, 2);
        assert_eq!(kernel.uptime_seconds, 90061);
        assert_eq!(kernel.uptime_display, "1d 1h 1m 1s");
        assert_eq!(kernel.boot_time_epoch, Some(1_700_000_000));
        assert!(kernel
            .cmdline
            .as_deref()
            .is_some_and(|c| c.contains("BOOT_IMAGE=/vmlinuz")));
    }
}
