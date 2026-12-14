use crate::model::{AuditFinding, AuditReport, PortExposure, PortProtocol, Severity, SystemReport};

fn push_finding(
    findings: &mut Vec<AuditFinding>,
    check: &str,
    severity: Severity,
    message: impl Into<String>,
    remediation: Option<&str>,
) {
    findings.push(AuditFinding {
        check: check.to_string(),
        severity,
        message: message.into(),
        remediation: remediation.map(str::to_string),
    });
}

fn check_memory_and_swap(report: &SystemReport, findings: &mut Vec<AuditFinding>) {
    if report.memory.total_kb > 0 {
        let pct = report.memory.use_percent;
        if pct > 90 {
            push_finding(
                findings,
                "memory.usage",
                Severity::Critical,
                format!("Memory usage critical: {pct}%"),
                Some("Close memory-heavy processes or increase physical RAM/swap."),
            );
        } else if pct > 75 {
            push_finding(
                findings,
                "memory.usage",
                Severity::Warn,
                format!("Memory usage high: {pct}%"),
                Some("Monitor active workloads for memory pressure."),
            );
        } else {
            push_finding(
                findings,
                "memory.usage",
                Severity::Ok,
                format!("Memory usage normal: {pct}%"),
                None,
            );
        }
    }

    if report.memory.swap_total_kb > 0 {
        let spct = report.memory.swap_use_percent;
        if spct > 80 {
            push_finding(
                findings,
                "memory.swap",
                Severity::Warn,
                format!("Swap usage high: {spct}%"),
                Some("Investigate memory pressure causing heavy swapping."),
            );
        } else {
            push_finding(
                findings,
                "memory.swap",
                Severity::Ok,
                format!("Swap usage normal: {spct}%"),
                None,
            );
        }
    }
}

fn check_cpu_and_thermals(report: &SystemReport, findings: &mut Vec<AuditFinding>) {
    let cores = report.cpu.logical_cores;
    if cores > 0 {
        let load = report.cpu.load_avg_1m;
        if load > (cores as f64) * 0.9 {
            push_finding(
                findings,
                "cpu.load",
                Severity::Warn,
                format!("CPU 1m load high: {load:.2} (logical cores: {cores})"),
                Some("Inspect top CPU-consuming processes via `syslens processes`."),
            );
        } else {
            push_finding(
                findings,
                "cpu.load",
                Severity::Ok,
                format!("CPU 1m load normal: {load:.2} (logical cores: {cores})"),
                None,
            );
        }
    }

    fn check_temp_reading(
        findings: &mut Vec<AuditFinding>,
        check: &str,
        label: &str,
        celsius: f64,
    ) {
        if celsius >= 80.0 {
            push_finding(
                findings,
                check,
                Severity::Critical,
                format!("Temperature critical: {label} = {celsius:.1}°C"),
                Some("Check cooling fans, airflow, and thermal paste."),
            );
        } else if celsius >= 60.0 {
            push_finding(
                findings,
                check,
                Severity::Warn,
                format!("Temperature elevated: {label} = {celsius:.1}°C"),
                None,
            );
        }
    }

    for zone in &report.temps.zones {
        check_temp_reading(findings, "thermals.zone", &zone.name, zone.celsius);
    }

    for hw in &report.temps.hwmon {
        let label = format!("{}/{}", hw.chip, hw.label.as_deref().unwrap_or(&hw.sensor));
        check_temp_reading(findings, "thermals.hwmon", &label, hw.celsius);
    }
}

fn check_storage_power_and_procs(report: &SystemReport, findings: &mut Vec<AuditFinding>) {
    for fs in &report.storage.filesystems {
        if fs.use_percent > 90 {
            push_finding(
                findings,
                "storage.capacity",
                Severity::Critical,
                format!(
                    "Filesystem {} usage critical: {}%",
                    fs.mount_point, fs.use_percent
                ),
                Some("Free disk space or expand the volume."),
            );
        } else if fs.use_percent > 75 {
            push_finding(
                findings,
                "storage.capacity",
                Severity::Warn,
                format!(
                    "Filesystem {} usage high: {}%",
                    fs.mount_point, fs.use_percent
                ),
                Some("Clean caches, old logs, or unused snapshots."),
            );
        }

        if fs.inodes_total > 0 {
            if fs.inodes_use_percent > 90 {
                push_finding(
                    findings,
                    "storage.inodes",
                    Severity::Critical,
                    format!(
                        "Filesystem {} inode usage critical: {}%",
                        fs.mount_point, fs.inodes_use_percent
                    ),
                    Some("Remove stale small files, caches, or unused build artifacts."),
                );
            } else if fs.inodes_use_percent > 75 {
                push_finding(
                    findings,
                    "storage.inodes",
                    Severity::Warn,
                    format!(
                        "Filesystem {} inode usage high: {}%",
                        fs.mount_point, fs.inodes_use_percent
                    ),
                    Some("Inspect directories with large numbers of small files."),
                );
            }
        }
    }

    for bat in &report.power.batteries {
        if let Some(cap) = bat.capacity_percent {
            if cap < 20 {
                push_finding(
                    findings,
                    "power.battery",
                    Severity::Warn,
                    format!("Battery {} capacity critical: {cap}%", bat.name),
                    Some("Connect AC power."),
                );
            } else if cap < 50 && bat.status.eq_ignore_ascii_case("Discharging") {
                push_finding(
                    findings,
                    "power.battery",
                    Severity::Warn,
                    format!("Battery {} capacity low: {cap}%", bat.name),
                    None,
                );
            }
        }
        if let Some(health) = bat.health_percent {
            if health < 50 {
                push_finding(
                    findings,
                    "power.battery_health",
                    Severity::Warn,
                    format!("Battery {} health degraded: {health}%", bat.name),
                    Some("Consider recalibrating or replacing the battery."),
                );
            }
        }
    }

    if report.processes.zombie > 0 {
        push_finding(
            findings,
            "processes.zombie",
            Severity::Warn,
            format!("Zombie processes detected: {}", report.processes.zombie),
            Some("Check parent services failing to reap child processes."),
        );
    }

    let uptime_days = report.kernel.uptime_seconds / 86400;
    if uptime_days > 60 {
        push_finding(
            findings,
            "kernel.uptime",
            Severity::Warn,
            format!("System uptime is {uptime_days} days — consider rebooting for kernel updates"),
            None,
        );
    }
}

fn check_security_posture(report: &SystemReport, findings: &mut Vec<AuditFinding>) {
    let sec = &report.security;

    match sec.aslr_level {
        Some(0) => push_finding(
            findings,
            "security.aslr",
            Severity::Critical,
            "ASLR is disabled (randomize_va_space=0)",
            Some("Set `kernel.randomize_va_space = 2` via sysctl."),
        ),
        Some(1) => push_finding(
            findings,
            "security.aslr",
            Severity::Warn,
            "ASLR is partial (randomize_va_space=1)",
            Some("Prefer full ASLR (`kernel.randomize_va_space = 2`)."),
        ),
        Some(2) => push_finding(
            findings,
            "security.aslr",
            Severity::Ok,
            "ASLR enabled (full)",
            None,
        ),
        _ => {}
    }

    match sec.ptrace_scope {
        Some(0) => push_finding(
            findings,
            "security.ptrace_scope",
            Severity::Warn,
            "Yama ptrace_scope=0 (any process can ptrace same-UID processes)",
            Some("Set `kernel.yama.ptrace_scope = 1` via sysctl."),
        ),
        Some(level) => push_finding(
            findings,
            "security.ptrace_scope",
            Severity::Ok,
            format!("Yama ptrace_scope={level}"),
            None,
        ),
        None => {}
    }

    let selinux_active = sec.selinux == "enforcing" || sec.selinux == "permissive";
    if sec.apparmor_enabled || selinux_active {
        let mac = if sec.apparmor_enabled {
            "AppArmor"
        } else {
            "SELinux"
        };
        push_finding(
            findings,
            "security.mac",
            Severity::Ok,
            format!("Mandatory access control active ({mac})"),
            None,
        );
    } else {
        push_finding(
            findings,
            "security.mac",
            Severity::Warn,
            "Neither AppArmor nor SELinux appears active",
            Some("Enable AppArmor or SELinux profiles if supported by your distribution."),
        );
    }

    if sec.secure_boot == "disabled" {
        push_finding(
            findings,
            "security.secure_boot",
            Severity::Warn,
            "UEFI Secure Boot is disabled",
            Some("Enable Secure Boot in UEFI firmware settings if supported."),
        );
    } else if sec.secure_boot == "enabled" {
        push_finding(
            findings,
            "security.secure_boot",
            Severity::Ok,
            "UEFI Secure Boot is enabled",
            None,
        );
    }

    if sec.reboot_required {
        push_finding(
            findings,
            "system.reboot_required",
            Severity::Warn,
            "Pending system reboot required (/var/run/reboot-required)",
            Some("Schedule a reboot to activate installed kernel/system updates."),
        );
    }

    if let Some(failed) = &sec.failed_systemd_units {
        if !failed.is_empty() {
            push_finding(
                findings,
                "system.systemd_failed",
                Severity::Warn,
                format!(
                    "{} failed systemd unit(s): {}",
                    failed.len(),
                    failed.join(", ")
                ),
                Some("Inspect failed services with `systemctl status <unit>`."),
            );
        } else {
            push_finding(
                findings,
                "system.systemd_failed",
                Severity::Ok,
                "No failed systemd units",
                None,
            );
        }
    }

    if sec.ssh.config_readable {
        if sec.ssh.permit_root_login.as_deref() == Some("yes") {
            push_finding(
                findings,
                "security.ssh_root_login",
                Severity::Critical,
                "SSH PermitRootLogin is enabled",
                Some("Set `PermitRootLogin no` or `prohibit-password` in /etc/ssh/sshd_config."),
            );
        }
        if sec.ssh.password_authentication.as_deref() == Some("yes") {
            push_finding(
                findings,
                "security.ssh_password_auth",
                Severity::Warn,
                "SSH PasswordAuthentication is enabled",
                Some("Disable password auth and use SSH keys (`PasswordAuthentication no`)."),
            );
        }
        let root_ok = matches!(
            sec.ssh.permit_root_login.as_deref(),
            Some("no" | "prohibit-password" | "without-password")
        );
        let pass_ok = sec.ssh.password_authentication.as_deref() == Some("no");
        if root_ok && pass_ok {
            push_finding(
                findings,
                "security.ssh_hardening",
                Severity::Ok,
                "SSH daemon config enforces key-based auth without root password login",
                None,
            );
        }
    }

    let mut weak_sysctls = Vec::new();
    let mut checked_sysctls = 0usize;
    for (name, val, rec) in [
        ("kernel.kptr_restrict", sec.kptr_restrict, 1u8),
        ("kernel.dmesg_restrict", sec.dmesg_restrict, 1u8),
        (
            "kernel.unprivileged_bpf_disabled",
            sec.unprivileged_bpf_disabled,
            1u8,
        ),
        ("fs.protected_symlinks", sec.protected_symlinks, 1u8),
        ("fs.protected_hardlinks", sec.protected_hardlinks, 1u8),
    ] {
        if let Some(v) = val {
            checked_sysctls += 1;
            if v < rec {
                weak_sysctls.push(format!("{name}={v}"));
            }
        }
    }
    if checked_sysctls > 0 {
        if weak_sysctls.is_empty() {
            push_finding(
                findings,
                "security.kernel_sysctls",
                Severity::Ok,
                format!("Kernel hardening sysctls enabled ({checked_sysctls}/{checked_sysctls})"),
                None,
            );
        } else {
            push_finding(
                findings,
                "security.kernel_sysctls",
                Severity::Warn,
                format!("Permissive kernel sysctl(s): {}", weak_sysctls.join(", ")),
                Some("Restrict kptr/dmesg/unprivileged BPF and enable symlink/hardlink protections via sysctl."),
            );
        }
    }

    if !sec.cpu_vulnerabilities.is_empty() {
        let unmitigated: Vec<&str> = sec
            .cpu_vulnerabilities
            .iter()
            .filter(|v| !v.mitigated)
            .map(|v| v.name.as_str())
            .collect();
        if unmitigated.is_empty() {
            push_finding(
                findings,
                "security.cpu_mitigations",
                Severity::Ok,
                format!(
                    "CPU hardware vulnerabilities mitigated ({}/{})",
                    sec.cpu_vulnerabilities.len(),
                    sec.cpu_vulnerabilities.len()
                ),
                None,
            );
        } else {
            push_finding(
                findings,
                "security.cpu_mitigations",
                Severity::Warn,
                format!(
                    "Unmitigated CPU vulnerability status: {}",
                    unmitigated.join(", ")
                ),
                Some("Ensure CPU microcode updates and kernel mitigations are installed/enabled."),
            );
        }
    }

    if sec.firewall.state == "active"
        || sec.firewall.state == "running"
        || sec.firewall.state == "configured"
    {
        push_finding(
            findings,
            "security.firewall",
            Severity::Ok,
            format!(
                "Firewall {} ({})",
                sec.firewall.state,
                sec.firewall.backend.as_deref().unwrap_or("unknown")
            ),
            None,
        );
    } else {
        push_finding(
            findings,
            "security.firewall",
            Severity::Warn,
            format!("Firewall not active ({})", sec.firewall.state),
            Some("Enable ufw, nftables, or firewalld to filter inbound traffic."),
        );
    }

    let mut exposed_services = Vec::new();
    let mut benign_udp = 0usize;
    for p in report
        .ports
        .iter()
        .filter(|p| p.exposure == PortExposure::Wildcard)
    {
        let is_udp = matches!(p.protocol, PortProtocol::Udp | PortProtocol::Udp6);
        let is_benign_udp =
            is_udp && (p.port == 67 || p.port == 68 || p.port == 5353 || p.port >= 32768);
        if is_benign_udp {
            benign_udp += 1;
        } else {
            let mut label = format!("{:?}:{}", p.protocol, p.port).to_lowercase();
            if let Some(svc) = &p.service {
                label.push_str(&format!("({svc})"));
            }
            exposed_services.push(label);
        }
    }
    if !exposed_services.is_empty() {
        push_finding(
            findings,
            "network.wildcard_ports",
            Severity::Warn,
            format!(
                "{} wildcard-bound service port(s): {}",
                exposed_services.len(),
                exposed_services.join(", ")
            ),
            Some("Verify exposed services or bind local-only daemons to 127.0.0.1 / ::1."),
        );
    } else if benign_udp > 0 {
        push_finding(
            findings,
            "network.wildcard_ports",
            Severity::Ok,
            format!("No exposed TCP/service wildcard ports ({benign_udp} mDNS/DHCP/ephemeral UDP socket(s))"),
            None,
        );
    }
}

/// Evaluate health and security audit rules against a collected [`SystemReport`].
pub fn evaluate(report: &SystemReport) -> AuditReport {
    let mut findings = Vec::new();
    check_memory_and_swap(report, &mut findings);
    check_cpu_and_thermals(report, &mut findings);
    check_storage_power_and_procs(report, &mut findings);
    check_security_posture(report, &mut findings);

    let ok_count = findings
        .iter()
        .filter(|f| f.severity == Severity::Ok)
        .count();
    let warn_count = findings
        .iter()
        .filter(|f| f.severity == Severity::Warn)
        .count();
    let critical_count = findings
        .iter()
        .filter(|f| f.severity == Severity::Critical)
        .count();

    AuditReport {
        findings,
        ok_count,
        warn_count,
        critical_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        FirewallStatus, ListeningPort, MemoryReport, PortExposure, PortProtocol, SecurityReport,
        SshPosture,
    };

    #[test]
    fn test_audit_flags_critical_and_warnings() {
        let report = SystemReport {
            memory: MemoryReport {
                total_kb: 1_000_000,
                use_percent: 95,
                ..Default::default()
            },
            security: SecurityReport {
                aslr_level: Some(0),
                ptrace_scope: Some(0),
                reboot_required: true,
                ssh: SshPosture {
                    config_readable: true,
                    permit_root_login: Some("yes".into()),
                    password_authentication: Some("yes".into()),
                    ..Default::default()
                },
                firewall: FirewallStatus {
                    backend: None,
                    state: "not_detected".into(),
                },
                ..Default::default()
            },
            ports: vec![ListeningPort {
                protocol: PortProtocol::Tcp,
                local_addr: "0.0.0.0".into(),
                port: 22,
                exposure: PortExposure::Wildcard,
                uid: 0,
                inode: 1,
                service: Some("ssh".into()),
                ..Default::default()
            }],
            ..Default::default()
        };

        let audit = evaluate(&report);
        assert_eq!(audit.critical_count, 3); // memory >90%, ASLR=0, SSH PermitRootLogin=yes
        assert!(audit.warn_count >= 5);
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "security.aslr" && f.severity == Severity::Critical));
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "network.wildcard_ports" && f.message.contains("tcp:22")));
    }

    #[test]
    fn test_audit_healthy_baseline() {
        let report = SystemReport {
            memory: MemoryReport {
                total_kb: 1_000_000,
                use_percent: 40,
                ..Default::default()
            },
            security: SecurityReport {
                aslr_level: Some(2),
                ptrace_scope: Some(1),
                apparmor_enabled: true,
                secure_boot: "enabled".into(),
                firewall: FirewallStatus {
                    backend: Some("ufw".into()),
                    state: "active".into(),
                },
                ..Default::default()
            },
            ..Default::default()
        };

        let audit = evaluate(&report);
        assert_eq!(audit.critical_count, 0);
        assert_eq!(audit.warn_count, 0);
        assert!(audit.ok_count >= 5);
    }

    #[test]
    fn test_audit_flags_hwmon_temps_and_inodes() {
        use crate::model::{FilesystemInfo, HwmonTemp, StorageReport, TempsReport};

        let report = SystemReport {
            temps: TempsReport {
                hwmon: vec![HwmonTemp {
                    chip: "k10temp".into(),
                    sensor: "temp1".into(),
                    label: Some("Tctl".into()),
                    celsius: 84.5,
                }],
                ..Default::default()
            },
            storage: StorageReport {
                filesystems: vec![FilesystemInfo {
                    mount_point: "/var".into(),
                    use_percent: 40,
                    inodes_total: 1000,
                    inodes_used: 950,
                    inodes_use_percent: 95,
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };

        let audit = evaluate(&report);
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "thermals.hwmon" && f.severity == Severity::Critical));
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "storage.inodes" && f.severity == Severity::Critical));
    }

    #[test]
    fn test_audit_kernel_sysctls_cpu_mitigations_and_benign_udp() {
        use crate::model::CpuVulnerability;

        let report = SystemReport {
            security: SecurityReport {
                aslr_level: Some(2),
                ptrace_scope: Some(1),
                apparmor_enabled: true,
                secure_boot: "enabled".into(),
                kptr_restrict: Some(0),
                dmesg_restrict: Some(1),
                unprivileged_bpf_disabled: Some(2),
                protected_symlinks: Some(1),
                protected_hardlinks: Some(1),
                ssh: SshPosture {
                    config_readable: true,
                    permit_root_login: Some("no".into()),
                    password_authentication: Some("no".into()),
                    ..Default::default()
                },
                firewall: FirewallStatus {
                    backend: Some("nftables".into()),
                    state: "active".into(),
                },
                cpu_vulnerabilities: vec![CpuVulnerability {
                    name: "spectre_v2".into(),
                    status: "Vulnerable".into(),
                    mitigated: false,
                }],
                ..Default::default()
            },
            ports: vec![ListeningPort {
                protocol: PortProtocol::Udp,
                local_addr: "0.0.0.0".into(),
                port: 5353,
                exposure: PortExposure::Wildcard,
                uid: 110,
                inode: 1,
                service: Some("mdns".into()),
                ..Default::default()
            }],
            ..Default::default()
        };

        let audit = evaluate(&report);
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "security.kernel_sysctls" && f.severity == Severity::Warn));
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "security.cpu_mitigations" && f.severity == Severity::Warn));
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "security.ssh_hardening" && f.severity == Severity::Ok));
        assert!(audit
            .findings
            .iter()
            .any(|f| f.check == "network.wildcard_ports" && f.severity == Severity::Ok));
    }
}
