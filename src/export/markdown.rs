use std::fmt::Write;

use crate::model::{AuditReport, Severity, SystemReport};
use crate::snapshot::{DiffKind, SnapshotDiff};
use crate::sysfs::format_bytes_short;

/// Escape pipe characters and newlines inside Markdown table cells.
fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

fn write_overview(out: &mut String, report: &SystemReport) {
    let _ = writeln!(out, "## Operating System & Kernel\n");
    let _ = writeln!(out, "| Property | Value |\n| --- | --- |");
    if let Some(name) = &report.os.pretty_name {
        let _ = writeln!(out, "| OS | {} |", md_cell(name));
    }
    let _ = writeln!(out, "| Hostname | {} |", md_cell(&report.os.hostname));
    let _ = writeln!(out, "| Architecture | {} |", md_cell(&report.os.arch));
    let _ = writeln!(
        out,
        "| Kernel | {} {} |",
        md_cell(&report.kernel.name),
        md_cell(&report.kernel.release)
    );
    let _ = writeln!(
        out,
        "| Uptime | {} |",
        md_cell(&report.kernel.uptime_display)
    );
    let _ = writeln!(out, "| Loaded Modules | {} |", report.kernel.loaded_modules);
    let _ = writeln!(
        out,
        "| Virtualization | {} |",
        md_cell(&report.virtualization.virt_type)
    );

    let _ = writeln!(out, "\n## Hardware, CPU & Memory\n");
    let _ = writeln!(out, "| Property | Value |\n| --- | --- |");
    if let Some(prod) = &report.dmi.product_name {
        let _ = writeln!(
            out,
            "| Machine | {} {} |",
            md_cell(report.dmi.sys_vendor.as_deref().unwrap_or("")),
            md_cell(prod)
        );
    }
    if let Some(board) = &report.dmi.board_name {
        let _ = writeln!(out, "| Board | {} |", md_cell(board));
    }
    if let Some(bios) = &report.dmi.bios_version {
        let _ = writeln!(
            out,
            "| BIOS | {} {} |",
            md_cell(report.dmi.bios_vendor.as_deref().unwrap_or("")),
            md_cell(bios)
        );
    }
    let _ = writeln!(out, "| Boot Mode | {} |", md_cell(&report.dmi.boot_mode));
    if let Some(model) = &report.cpu.model {
        let _ = writeln!(out, "| CPU | {} |", md_cell(model));
    }
    let _ = writeln!(
        out,
        "| Cores | {} physical / {} logical |",
        report.cpu.physical_cores, report.cpu.logical_cores
    );
    if let Some(gov) = &report.cpu.governor {
        let _ = writeln!(out, "| CPU Governor | {} |", md_cell(gov));
    }
    let _ = writeln!(
        out,
        "| Load (1/5/15m) | {:.2} / {:.2} / {:.2} |",
        report.cpu.load_avg_1m, report.cpu.load_avg_5m, report.cpu.load_avg_15m
    );
    if let Some(pct) = report.cpu.usage_percent {
        let _ = writeln!(out, "| CPU Usage | {pct}% |");
    }
    let _ = writeln!(
        out,
        "| Memory | {} ({}%) |",
        md_cell(&report.memory.human),
        report.memory.use_percent
    );
    if report.memory.swap_total_kb > 0 {
        let _ = writeln!(
            out,
            "| Swap | {} / {} MiB ({}%) |",
            report.memory.swap_used_kb / 1024,
            report.memory.swap_total_kb / 1024,
            report.memory.swap_use_percent
        );
    }
}

/// Export a concise [`SystemReport`] overview as GitHub-Flavored Markdown.
pub fn render_minimal(report: &SystemReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# syslens System Overview\n");
    let _ = writeln!(
        out,
        "**Version:** `v{}` | **Host:** `{}`\n",
        env!("CARGO_PKG_VERSION"),
        md_cell(&report.os.hostname)
    );
    write_overview(&mut out, report);
    if let Some(root_fs) = report
        .storage
        .filesystems
        .iter()
        .find(|f| f.mount_point == "/")
        .or_else(|| report.storage.filesystems.first())
    {
        let _ = writeln!(out, "\n## Root Filesystem\n");
        let _ = writeln!(out, "| Mount | Type | Used | Total | Use% |");
        let _ = writeln!(out, "| --- | --- | --- | --- | --- |");
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {}% |",
            md_cell(&root_fs.mount_point),
            md_cell(&root_fs.fs_type),
            md_cell(&root_fs.used_human),
            md_cell(&root_fs.total_human),
            root_fs.use_percent
        );
    }
    out
}

/// Export a full [`SystemReport`] across all subsystems as GitHub-Flavored Markdown tables.
pub fn render_full(report: &SystemReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# syslens System Report\n");
    let _ = writeln!(
        out,
        "**Version:** `v{}` | **Host:** `{}`\n",
        env!("CARGO_PKG_VERSION"),
        md_cell(&report.os.hostname)
    );

    write_overview(&mut out, report);

    if !report.gpu.is_empty() || !report.displays.connectors.is_empty() {
        let _ = writeln!(out, "\n## GPU & Displays\n");
        if !report.gpu.is_empty() {
            let _ = writeln!(out, "| Slot | Adapter | Driver | VRAM |");
            let _ = writeln!(out, "| --- | --- | --- | --- |");
            for g in &report.gpu {
                let vram = g
                    .vram_mb
                    .map_or_else(|| "-".to_string(), |v| format!("{v} MiB"));
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} |",
                    md_cell(g.slot.as_deref().unwrap_or("-")),
                    md_cell(&g.description),
                    md_cell(g.driver.as_deref().unwrap_or("-")),
                    vram
                );
            }
        }
        if !report.displays.connectors.is_empty() {
            let _ = writeln!(out, "\n| Connector | Status | Resolution | Monitor |");
            let _ = writeln!(out, "| --- | --- | --- | --- |");
            for c in &report.displays.connectors {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} |",
                    md_cell(&c.name),
                    md_cell(&c.status),
                    md_cell(c.resolution.as_deref().unwrap_or("-")),
                    md_cell(c.monitor_name.as_deref().unwrap_or("-"))
                );
            }
        }
    }

    if !report.audio.pci_devices.is_empty() || !report.audio.alsa_cards.is_empty() {
        let _ = writeln!(out, "\n## Audio\n");
        let _ = writeln!(out, "| Source | Details |\n| --- | --- |");
        for dev in &report.audio.pci_devices {
            let _ = writeln!(
                out,
                "| PCI {} | {} |",
                md_cell(&dev.slot),
                md_cell(&dev.description)
            );
        }
        for card in &report.audio.alsa_cards {
            let _ = writeln!(out, "| ALSA | {} |", md_cell(card));
        }
    }

    if !report.storage.disks.is_empty() || !report.storage.filesystems.is_empty() {
        let _ = writeln!(out, "\n## Storage & Filesystems\n");
        if !report.storage.disks.is_empty() {
            let _ = writeln!(out, "| Disk | Size | Type | Model |");
            let _ = writeln!(out, "| --- | --- | --- | --- |");
            for d in &report.storage.disks {
                let _ = writeln!(
                    out,
                    "| /dev/{} | {} | {} | {} |",
                    md_cell(&d.name),
                    md_cell(&d.size_human),
                    md_cell(d.media_type.as_deref().unwrap_or("-")),
                    md_cell(d.model.as_deref().unwrap_or("-"))
                );
            }
            let _ = writeln!(out);
        }
        if !report.storage.filesystems.is_empty() {
            let _ = writeln!(
                out,
                "| Device | Mount | Type | Used | Total | Use% | Inodes% |"
            );
            let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- |");
            for fs in &report.storage.filesystems {
                let inodes = if fs.inodes_total > 0 {
                    format!("{}%", fs.inodes_use_percent)
                } else {
                    "-".into()
                };
                let _ = writeln!(
                    out,
                    "| {} | {} | {} | {} | {} | {}% | {} |",
                    md_cell(&fs.device),
                    md_cell(&fs.mount_point),
                    md_cell(&fs.fs_type),
                    md_cell(&fs.used_human),
                    md_cell(&fs.total_human),
                    fs.use_percent,
                    inodes
                );
            }
        }
    }

    if !report.network.interfaces.is_empty() {
        let _ = writeln!(out, "\n## Network\n");
        let _ = writeln!(
            out,
            "| Interface | Kind | State | IPv4 | MAC | Speed | RX / TX |"
        );
        let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- | --- |");
        for iface in &report.network.interfaces {
            let speed = iface
                .speed_mbps
                .map_or_else(|| "-".to_string(), |s| format!("{s} Mb/s"));
            let ips = if iface.ipv4_addrs.is_empty() {
                "-".to_string()
            } else {
                iface.ipv4_addrs.join(", ")
            };
            let traffic = format!(
                "{} / {}",
                format_bytes_short(iface.rx_bytes),
                format_bytes_short(iface.tx_bytes)
            );
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {} | {} |",
                md_cell(&iface.name),
                md_cell(iface.kind.as_deref().unwrap_or("-")),
                md_cell(&iface.operstate),
                md_cell(&ips),
                md_cell(iface.mac_address.as_deref().unwrap_or("-")),
                speed,
                traffic
            );
        }
        if let Some(gw) = &report.network.default_gateway {
            let _ = writeln!(
                out,
                "\n**Default Gateway:** `{}` via `{}`",
                md_cell(gw),
                md_cell(report.network.default_interface.as_deref().unwrap_or("?"))
            );
        }
        if !report.network.dns_servers.is_empty() {
            let _ = writeln!(
                out,
                "\n**DNS Servers:** {}",
                md_cell(&report.network.dns_servers.join(", "))
            );
        }
    }

    if !report.ports.is_empty() {
        let _ = writeln!(out, "\n## Listening Ports\n");
        let _ = writeln!(
            out,
            "| Protocol | Address | Port | Service | Scope | User |"
        );
        let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
        for p in &report.ports {
            let user = p
                .user
                .as_deref()
                .map_or_else(|| p.uid.to_string(), |u| format!("{u} ({})", p.uid));
            let _ = writeln!(
                out,
                "| {:?} | {} | {} | {} | {:?} | {} |",
                p.protocol,
                md_cell(&p.local_addr),
                p.port,
                md_cell(p.service.as_deref().unwrap_or("-")),
                p.exposure,
                md_cell(&user)
            );
        }
    }

    if !report.power.batteries.is_empty()
        || !report.temps.zones.is_empty()
        || !report.temps.hwmon.is_empty()
        || !report.fans.is_empty()
    {
        let _ = writeln!(out, "\n## Power, Thermals & Fans\n");
        let _ = writeln!(out, "| Sensor | Reading |\n| --- | --- |");
        for b in &report.power.batteries {
            let pct = b
                .capacity_percent
                .map_or_else(|| "?".into(), |c| format!("{c}%"));
            let health = b
                .health_percent
                .map_or_else(String::new, |h| format!(", health {h}%"));
            let _ = writeln!(
                out,
                "| Battery {} | {} ({pct}{health}) |",
                md_cell(&b.name),
                md_cell(&b.status)
            );
        }
        for z in &report.temps.zones {
            let _ = writeln!(out, "| Thermal {} | {:.1}°C |", md_cell(&z.name), z.celsius);
        }
        for h in &report.temps.hwmon {
            let label = h.label.as_deref().unwrap_or(&h.sensor);
            let _ = writeln!(
                out,
                "| {}/{} | {:.1}°C |",
                md_cell(&h.chip),
                md_cell(label),
                h.celsius
            );
        }
        for f in &report.fans {
            let _ = writeln!(
                out,
                "| Fan {}/{} | {} RPM |",
                md_cell(&f.chip),
                md_cell(&f.name),
                f.rpm
            );
        }
    }

    if !report.usb.is_empty() || !report.pci.is_empty() {
        let _ = writeln!(out, "\n## USB & PCI Devices\n");
        if !report.usb.is_empty() {
            let _ = writeln!(out, "| Bus/Dev | ID | USB Description | Speed |");
            let _ = writeln!(out, "| --- | --- | --- | --- |");
            for u in &report.usb {
                let _ = writeln!(
                    out,
                    "| {}:{} | {}:{} | {} | {} |",
                    md_cell(&u.bus),
                    md_cell(&u.device),
                    md_cell(&u.vendor_id),
                    md_cell(&u.product_id),
                    md_cell(&u.description),
                    md_cell(u.speed_mbps.as_deref().unwrap_or("-"))
                );
            }
            let _ = writeln!(out);
        }
        if !report.pci.is_empty() {
            let _ = writeln!(out, "| Slot | Device | Driver |");
            let _ = writeln!(out, "| --- | --- | --- |");
            for p in &report.pci {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} |",
                    md_cell(&p.slot),
                    md_cell(&p.description),
                    md_cell(p.driver.as_deref().unwrap_or("-"))
                );
            }
        }
    }

    if report.processes.total > 0 {
        let _ = writeln!(out, "\n## Processes\n");
        let _ = writeln!(
            out,
            "**Totals:** {} total ({} running, {} sleeping, {} idle, {} zombie, {} stopped)\n",
            report.processes.total,
            report.processes.running,
            report.processes.sleeping,
            report.processes.idle,
            report.processes.zombie,
            report.processes.stopped
        );
        if !report.processes.top_mem.is_empty() {
            let _ = writeln!(out, "| PID | RSS | Command |\n| --- | --- | --- |");
            for p in &report.processes.top_mem {
                let _ = writeln!(
                    out,
                    "| {} | {} | {} |",
                    p.pid,
                    format_bytes_short(p.rss_kb.saturating_mul(1024)),
                    md_cell(&p.command)
                );
            }
        }
    }

    let _ = writeln!(out, "\n## Security Posture\n");
    let _ = writeln!(out, "| Check | Status |\n| --- | --- |");
    let _ = writeln!(out, "| ASLR | {} |", md_cell(&report.security.aslr));
    let _ = writeln!(
        out,
        "| AppArmor | {} |",
        if report.security.apparmor_enabled {
            "enabled"
        } else {
            "disabled"
        }
    );
    let _ = writeln!(out, "| SELinux | {} |", md_cell(&report.security.selinux));
    if let Some(lsm) = &report.security.lsm_stack {
        let _ = writeln!(out, "| LSM Stack | {} |", md_cell(lsm));
    }
    if let Some(ld) = &report.security.lockdown {
        let _ = writeln!(out, "| Lockdown | {} |", md_cell(ld));
    }
    let _ = writeln!(
        out,
        "| Secure Boot | {} |",
        md_cell(&report.security.secure_boot)
    );
    let _ = writeln!(
        out,
        "| Firewall | {} ({}) |",
        md_cell(&report.security.firewall.state),
        md_cell(
            report
                .security
                .firewall
                .backend
                .as_deref()
                .unwrap_or("none")
        )
    );
    let _ = writeln!(
        out,
        "| Reboot Required | {} |",
        if report.security.reboot_required {
            "yes"
        } else {
            "no"
        }
    );

    out
}

/// Alias for [`render_full`].
pub fn render_report(report: &SystemReport) -> String {
    render_full(report)
}

/// Export an [`AuditReport`] (`doctor` / `audit`) as GitHub-Flavored Markdown.
pub fn render_audit(audit: &AuditReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# syslens Health & Security Audit\n");
    let _ = writeln!(
        out,
        "**Version:** `v{}` | **Summary:** {} ok, {} warning(s), {} critical\n",
        env!("CARGO_PKG_VERSION"),
        audit.ok_count,
        audit.warn_count,
        audit.critical_count
    );
    let _ = writeln!(out, "| Severity | Check | Message | Remediation |");
    let _ = writeln!(out, "| --- | --- | --- | --- |");
    for f in &audit.findings {
        let sev = match f.severity {
            Severity::Ok => "OK",
            Severity::Warn => "WARN",
            Severity::Critical => "CRITICAL",
        };
        let _ = writeln!(
            out,
            "| {sev} | `{}` | {} | {} |",
            md_cell(&f.check),
            md_cell(&f.message),
            md_cell(f.remediation.as_deref().unwrap_or("-"))
        );
    }
    out
}

/// Export a [`SnapshotDiff`] as GitHub-Flavored Markdown.
pub fn render_snapshot_diff(diff: &SnapshotDiff) -> String {
    let mut out = String::new();
    let target = diff.target.as_deref().unwrap_or("current");
    let _ = writeln!(out, "# syslens Snapshot Diff\n");
    let _ = writeln!(
        out,
        "**Baseline:** `{}` | **Target:** `{}` | **Summary:** {} changed, {} added, {} removed\n",
        md_cell(&diff.baseline),
        md_cell(target),
        diff.changed_count,
        diff.added_count,
        diff.removed_count
    );
    if diff.entries.is_empty() {
        let _ = writeln!(out, "No changes detected.");
        return out;
    }
    let _ = writeln!(out, "| Change | Path | Old | New |");
    let _ = writeln!(out, "| --- | --- | --- | --- |");
    for e in &diff.entries {
        let kind = match e.kind {
            DiffKind::Added => "ADDED",
            DiffKind::Removed => "REMOVED",
            DiffKind::Changed => "CHANGED",
        };
        let _ = writeln!(
            out,
            "| {kind} | `{}` | {} | {} |",
            md_cell(&e.path),
            md_cell(e.old_value.as_deref().unwrap_or("-")),
            md_cell(e.new_value.as_deref().unwrap_or("-"))
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AuditFinding, OsReport};

    #[test]
    fn test_markdown_report_contains_tables_and_escapes_pipes() {
        let report = SystemReport {
            os: OsReport {
                hostname: "host|prod".into(),
                pretty_name: Some("Linux Mint".into()),
                arch: "x86_64".into(),
                ..Default::default()
            },
            ..Default::default()
        };
        let md = render_report(&report);
        assert!(md.contains("# syslens System Report"));
        assert!(md.contains("host\\|prod"));
        assert!(md.contains("| OS | Linux Mint |"));

        let min = render_minimal(&report);
        assert!(min.contains("# syslens System Overview"));
    }

    #[test]
    fn test_markdown_audit_and_diff() {
        let audit = AuditReport {
            findings: vec![AuditFinding {
                check: "security.aslr".into(),
                severity: Severity::Ok,
                message: "ASLR enabled".into(),
                remediation: None,
            }],
            ok_count: 1,
            warn_count: 0,
            critical_count: 0,
        };
        let md_audit = render_audit(&audit);
        assert!(md_audit.contains("# syslens Health & Security Audit"));
        assert!(md_audit.contains("`security.aslr`"));

        let diff = SnapshotDiff {
            baseline: "a.json".into(),
            target: Some("b.json".into()),
            ..Default::default()
        };
        let md_diff = render_snapshot_diff(&diff);
        assert!(md_diff.contains("No changes detected."));
    }
}
