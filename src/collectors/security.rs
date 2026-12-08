use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::{FirewallStatus, SecurityReport, SshPosture};
use crate::sysfs::{read_trimmed, read_u64, sorted_dir_entries};

fn collect_aslr(proc_root: &Path) -> (Option<u8>, String) {
    let level = read_u64(&proc_root.join("sys/kernel/randomize_va_space")).map(|v| v as u8);
    let label = match level {
        Some(0) => "disabled",
        Some(1) => "partial (randomize stack/libs)",
        Some(2) => "full (randomize heap too)",
        Some(_) => "custom",
        None => "unknown",
    };
    (level, label.to_string())
}

fn collect_selinux(sys_root: &Path, probe_cmds: bool) -> String {
    let enforce_path = sys_root.join("fs/selinux/enforce");
    if let Some(val) = read_trimmed(&enforce_path) {
        return match val.as_str() {
            "1" => "enforcing".into(),
            "0" => "permissive".into(),
            other => other.to_string(),
        };
    }

    if probe_cmds {
        if let Ok(out) = Command::new("getenforce").output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_lowercase();
                if !s.is_empty() {
                    return s;
                }
            }
        }
    }

    "not_present".into()
}

fn collect_secure_boot(sys_root: &Path) -> String {
    let efivars = sys_root.join("firmware/efi/efivars");
    let matches = sorted_dir_entries(&efivars, |name, path| {
        path.is_file() && name.starts_with("SecureBoot-")
    });
    let Some(sb_file) = matches.into_iter().next() else {
        return "N/A".into();
    };

    let Ok(bytes) = fs::read(sb_file) else {
        return "unknown".into();
    };
    // EFI variable format: 4-byte attributes followed by 1-byte boolean payload
    match bytes.get(4).copied() {
        Some(1) => "enabled".into(),
        Some(0) => "disabled".into(),
        _ => "unknown".into(),
    }
}

fn collect_failed_systemd_units(root: &Path, probe_cmds: bool) -> Option<Vec<String>> {
    if !probe_cmds || !root.join("run/systemd/system").is_dir() {
        return None;
    }

    let out = Command::new("systemctl")
        .args(["--failed", "--no-legend", "--plain"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }

    let units: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect();
    Some(units)
}

fn parse_sshd_file(path: &Path, posture: &mut SshPosture) {
    let Ok(content) = fs::read_to_string(path) else {
        return;
    };
    posture.config_readable = true;

    for raw_line in content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(key), Some(val)) = (parts.next(), parts.next()) else {
            continue;
        };

        // OpenSSH uses first-match-wins semantics for directives.
        if key.eq_ignore_ascii_case("Port") && posture.port.is_none() {
            posture.port = val.parse().ok();
        } else if key.eq_ignore_ascii_case("PermitRootLogin") && posture.permit_root_login.is_none()
        {
            posture.permit_root_login = Some(val.to_lowercase());
        } else if key.eq_ignore_ascii_case("PasswordAuthentication")
            && posture.password_authentication.is_none()
        {
            posture.password_authentication = Some(val.to_lowercase());
        } else if key.eq_ignore_ascii_case("PubkeyAuthentication")
            && posture.pubkey_authentication.is_none()
        {
            posture.pubkey_authentication = Some(val.to_lowercase());
        }
    }
}

fn collect_ssh_posture(etc_root: &Path) -> SshPosture {
    let mut posture = SshPosture::default();
    let conf_dir = etc_root.join("ssh/sshd_config.d");
    for dropin in sorted_dir_entries(&conf_dir, |name, p| p.is_file() && name.ends_with(".conf")) {
        parse_sshd_file(&dropin, &mut posture);
    }
    parse_sshd_file(&etc_root.join("ssh/sshd_config"), &mut posture);
    posture
}

fn collect_firewall(etc_root: &Path, probe_cmds: bool) -> FirewallStatus {
    let ufw_conf = etc_root.join("ufw/ufw.conf");
    if let Ok(content) = fs::read_to_string(&ufw_conf) {
        let enabled = content
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case("ENABLED=yes"));
        return FirewallStatus {
            backend: Some("ufw".into()),
            state: if enabled { "active" } else { "inactive" }.into(),
        };
    }

    if probe_cmds {
        if let Ok(out) = Command::new("firewall-cmd").arg("--state").output() {
            if out.status.success() {
                let st = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !st.is_empty() {
                    return FirewallStatus {
                        backend: Some("firewalld".into()),
                        state: st,
                    };
                }
            }
        }
    }

    if etc_root.join("nftables.conf").is_file() {
        return FirewallStatus {
            backend: Some("nftables".into()),
            state: "configured".into(),
        };
    }

    FirewallStatus {
        backend: None,
        state: "not_detected".into(),
    }
}

/// Collect unprivileged host security posture under custom root paths.
pub fn collect_from(
    root: &Path,
    sys_root: &Path,
    proc_root: &Path,
    etc_root: &Path,
    probe_cmds: bool,
) -> Result<SecurityReport, String> {
    let (aslr_level, aslr) = collect_aslr(proc_root);
    let ptrace_scope = read_u64(&proc_root.join("sys/kernel/yama/ptrace_scope")).map(|v| v as u8);

    let apparmor_dir = sys_root.join("kernel/security/apparmor");
    let apparmor_enabled = apparmor_dir.is_dir();
    let apparmor_profiles = if apparmor_enabled {
        fs::read_to_string(apparmor_dir.join("profiles"))
            .ok()
            .map(|c| c.lines().filter(|l| !l.trim().is_empty()).count())
    } else {
        None
    };

    let selinux = collect_selinux(sys_root, probe_cmds);
    let secure_boot = collect_secure_boot(sys_root);
    let reboot_required =
        root.join("var/run/reboot-required").exists() || root.join("run/reboot-required").exists();
    let failed_systemd_units = collect_failed_systemd_units(root, probe_cmds);
    let ssh = collect_ssh_posture(etc_root);
    let firewall = collect_firewall(etc_root, probe_cmds);

    Ok(SecurityReport {
        aslr_level,
        aslr,
        ptrace_scope,
        apparmor_enabled,
        apparmor_profiles,
        selinux,
        secure_boot,
        reboot_required,
        failed_systemd_units,
        ssh,
        firewall,
    })
}

/// Collect unprivileged host security posture from standard Linux paths.
pub fn collect() -> Result<SecurityReport, String> {
    collect_from(
        Path::new("/"),
        Path::new("/sys"),
        Path::new("/proc"),
        Path::new("/etc"),
        true,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_security_from_synthetic_roots() {
        let root = TestRoot::new("security");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");
        let etc_root = root.mkdir("etc");

        root.write("proc/sys/kernel/randomize_va_space", "2\n");
        root.write("proc/sys/kernel/yama/ptrace_scope", "1\n");
        root.write("sys/kernel/security/apparmor/profiles", "usr.bin.foo\n");
        fs::write(
            sys_root
                .join("firmware/efi/efivars")
                .join("SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c"),
            {
                let mut p = vec![0x06, 0x00, 0x00, 0x00, 0x01];
                let _ = root.mkdir("sys/firmware/efi/efivars");
                p[4] = 1;
                p
            },
        )
        .expect("write secureboot var");

        root.write(
            "var/run/reboot-required",
            "*** System restart required ***\n",
        );
        root.write(
            "etc/ssh/sshd_config.d/01-hardening.conf",
            "PermitRootLogin no\nPasswordAuthentication no\n",
        );
        root.write(
            "etc/ssh/sshd_config",
            "Port 2222\nPermitRootLogin yes\nPubkeyAuthentication yes\n",
        );
        root.write("etc/ufw/ufw.conf", "ENABLED=yes\n");

        let sec = collect_from(root.path(), &sys_root, &proc_root, &etc_root, false)
            .expect("security collect succeeds");

        assert_eq!(sec.aslr_level, Some(2));
        assert_eq!(sec.ptrace_scope, Some(1));
        assert!(sec.apparmor_enabled);
        assert_eq!(sec.apparmor_profiles, Some(1));
        assert_eq!(sec.secure_boot, "enabled");
        assert!(sec.reboot_required);
        assert!(sec.ssh.config_readable);
        assert_eq!(sec.ssh.port, Some(2222));
        // Drop-in first-match-wins overrides PermitRootLogin yes
        assert_eq!(sec.ssh.permit_root_login.as_deref(), Some("no"));
        assert_eq!(sec.ssh.password_authentication.as_deref(), Some("no"));
        assert_eq!(sec.firewall.backend.as_deref(), Some("ufw"));
        assert_eq!(sec.firewall.state, "active");
    }
}
