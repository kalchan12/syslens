use std::fmt::Write;

use crate::model::SystemReport;

/// Escape pipe characters inside Markdown table cells.
fn md_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

/// Export a full [`SystemReport`] as GitHub-Flavored Markdown tables.
pub fn render_report(report: &SystemReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# syslens System Report\n");
    let _ = writeln!(
        out,
        "**Version:** `v{}` | **Host:** `{}`\n",
        env!("CARGO_PKG_VERSION"),
        md_cell(&report.os.hostname)
    );

    let _ = writeln!(out, "## Operating System & Kernel\n");
    let _ = writeln!(out, "| Property | Value |\n| --- | --- |");
    if let Some(name) = &report.os.pretty_name {
        let _ = writeln!(out, "| OS | {} |", md_cell(name));
    }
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
    let _ = writeln!(
        out,
        "| Virtualization | {} |",
        md_cell(&report.virtualization.virt_type)
    );

    let _ = writeln!(out, "\n## Hardware & CPU\n");
    let _ = writeln!(out, "| Property | Value |\n| --- | --- |");
    if let Some(prod) = &report.dmi.product_name {
        let _ = writeln!(
            out,
            "| Machine | {} {} |",
            md_cell(report.dmi.sys_vendor.as_deref().unwrap_or("")),
            md_cell(prod)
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
    let _ = writeln!(
        out,
        "| Load (1/5/15m) | {:.2} / {:.2} / {:.2} |",
        report.cpu.load_avg_1m, report.cpu.load_avg_5m, report.cpu.load_avg_15m
    );
    let _ = writeln!(
        out,
        "| Memory | {} ({}%) |",
        md_cell(&report.memory.human),
        report.memory.use_percent
    );

    if !report.storage.filesystems.is_empty() {
        let _ = writeln!(out, "\n## Filesystems\n");
        let _ = writeln!(out, "| Device | Mount | Type | Used | Total | Use% |");
        let _ = writeln!(out, "| --- | --- | --- | --- | --- | --- |");
        for fs in &report.storage.filesystems {
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} | {} | {}% |",
                md_cell(&fs.device),
                md_cell(&fs.mount_point),
                md_cell(&fs.fs_type),
                md_cell(&fs.used_human),
                md_cell(&fs.total_human),
                fs.use_percent
            );
        }
    }

    if !report.network.interfaces.is_empty() {
        let _ = writeln!(out, "\n## Network\n");
        let _ = writeln!(out, "| Interface | State | MAC | Speed |");
        let _ = writeln!(out, "| --- | --- | --- | --- |");
        for iface in &report.network.interfaces {
            let speed = iface
                .speed_mbps
                .map_or_else(|| "-".to_string(), |s| format!("{s} Mb/s"));
            let _ = writeln!(
                out,
                "| {} | {} | {} | {} |",
                md_cell(&iface.name),
                md_cell(&iface.operstate),
                md_cell(iface.mac_address.as_deref().unwrap_or("-")),
                speed
            );
        }
    }

    if !report.ports.is_empty() {
        let _ = writeln!(out, "\n## Listening Ports\n");
        let _ = writeln!(out, "| Protocol | Address | Port | Scope | UID |");
        let _ = writeln!(out, "| --- | --- | --- | --- | --- |");
        for p in &report.ports {
            let _ = writeln!(
                out,
                "| {:?} | {} | {} | {:?} | {} |",
                p.protocol,
                md_cell(&p.local_addr),
                p.port,
                p.exposure,
                p.uid
            );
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

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::OsReport;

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
    }
}
