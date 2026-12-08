use std::fmt::Write;

use crate::model::SystemReport;

/// Strictly escape HTML special characters to prevent XSS in generated reports.
pub fn html_escape(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn row(out: &mut String, label: &str, value: &str) {
    let _ = writeln!(
        out,
        "<tr><td>{}</td><td>{}</td></tr>",
        html_escape(label),
        html_escape(value)
    );
}

/// Export a self-contained dark responsive HTML5 report with strict XSS escaping.
pub fn render_report(report: &SystemReport) -> String {
    let mut out = String::new();
    let host = html_escape(&report.os.hostname);
    let version = html_escape(env!("CARGO_PKG_VERSION"));

    let _ = writeln!(
        out,
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>syslens Report - {host}</title>
<style>
  body {{ font-family: system-ui, -apple-system, 'Segoe UI', sans-serif; background: #0d1117; color: #c9d1d9; padding: 24px; max-width: 1040px; margin: auto; }}
  h1 {{ color: #58a6ff; border-bottom: 1px solid #30363d; padding-bottom: 10px; }}
  h2 {{ color: #58a6ff; margin-top: 28px; border-bottom: 1px solid #21262d; padding-bottom: 6px; }}
  table {{ width: 100%; border-collapse: collapse; margin: 10px 0; }}
  th, td {{ padding: 8px 12px; text-align: left; border-bottom: 1px solid #21262d; }}
  th {{ color: #8b949e; font-weight: 600; }}
  tr:hover {{ background: #161b22; }}
  .footer {{ margin-top: 36px; color: #8b949e; font-size: 12px; text-align: center; }}
</style>
</head>
<body>
<h1>syslens System Report</h1>
<p><strong>Host:</strong> {host} &nbsp;|&nbsp; <strong>Version:</strong> v{version}</p>"#
    );

    let _ = writeln!(out, "<h2>Operating System &amp; Kernel</h2>\n<table>");
    if let Some(os_name) = &report.os.pretty_name {
        row(&mut out, "Distribution", os_name);
    }
    row(&mut out, "Hostname", &report.os.hostname);
    row(&mut out, "Architecture", &report.os.arch);
    row(
        &mut out,
        "Kernel",
        &format!("{} {}", report.kernel.name, report.kernel.release),
    );
    row(&mut out, "Uptime", &report.kernel.uptime_display);
    row(&mut out, "Virtualization", &report.virtualization.virt_type);
    let _ = writeln!(out, "</table>");

    let _ = writeln!(out, "<h2>Hardware, CPU &amp; Memory</h2>\n<table>");
    if let Some(prod) = &report.dmi.product_name {
        row(
            &mut out,
            "Machine",
            &format!(
                "{} {}",
                report.dmi.sys_vendor.as_deref().unwrap_or(""),
                prod
            ),
        );
    }
    row(&mut out, "Boot Mode", &report.dmi.boot_mode);
    if let Some(model) = &report.cpu.model {
        row(&mut out, "CPU", model);
    }
    row(
        &mut out,
        "Cores",
        &format!(
            "{} physical / {} logical",
            report.cpu.physical_cores, report.cpu.logical_cores
        ),
    );
    row(
        &mut out,
        "Memory",
        &format!("{} ({}%)", report.memory.human, report.memory.use_percent),
    );
    let _ = writeln!(out, "</table>");

    if !report.storage.filesystems.is_empty() {
        let _ = writeln!(
            out,
            "<h2>Filesystems</h2>\n<table>\n<tr><th>Device</th><th>Mount</th><th>Type</th><th>Used</th><th>Total</th><th>Use%</th></tr>"
        );
        for fs in &report.storage.filesystems {
            let _ = writeln!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}%</td></tr>",
                html_escape(&fs.device),
                html_escape(&fs.mount_point),
                html_escape(&fs.fs_type),
                html_escape(&fs.used_human),
                html_escape(&fs.total_human),
                fs.use_percent
            );
        }
        let _ = writeln!(out, "</table>");
    }

    if !report.ports.is_empty() {
        let _ = writeln!(
            out,
            "<h2>Listening Ports</h2>\n<table>\n<tr><th>Protocol</th><th>Address</th><th>Port</th><th>Scope</th></tr>"
        );
        for p in &report.ports {
            let _ = writeln!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                html_escape(&format!("{:?}", p.protocol).to_lowercase()),
                html_escape(&p.local_addr),
                p.port,
                html_escape(&format!("{:?}", p.exposure).to_lowercase()),
            );
        }
        let _ = writeln!(out, "</table>");
    }

    let _ = writeln!(out, "<h2>Security Posture</h2>\n<table>");
    row(&mut out, "ASLR", &report.security.aslr);
    row(
        &mut out,
        "AppArmor",
        if report.security.apparmor_enabled {
            "enabled"
        } else {
            "disabled"
        },
    );
    row(&mut out, "SELinux", &report.security.selinux);
    row(&mut out, "Secure Boot", &report.security.secure_boot);
    row(
        &mut out,
        "Firewall",
        &format!(
            "{} ({})",
            report.security.firewall.state,
            report
                .security
                .firewall
                .backend
                .as_deref()
                .unwrap_or("none")
        ),
    );
    let _ = writeln!(out, "</table>");

    let _ = writeln!(
        out,
        "<div class=\"footer\">Generated by syslens v{version}</div>\n</body>\n</html>"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CpuReport, FilesystemInfo, OsReport, StorageReport};

    #[test]
    fn test_html_escape_xss_payloads() {
        assert_eq!(
            html_escape("<script>alert('xss' & \"1\")</script>"),
            "&lt;script&gt;alert(&#39;xss&#39; &amp; &quot;1&quot;)&lt;/script&gt;"
        );
    }

    #[test]
    fn test_html_report_escapes_injected_fields() {
        let report = SystemReport {
            os: OsReport {
                hostname: "<script>alert(1)</script>".into(),
                pretty_name: Some("Ubuntu \"<img src=x onerror=alert(1)>".into()),
                ..Default::default()
            },
            cpu: CpuReport {
                model: Some("CPU <script>evil()</script>".into()),
                ..Default::default()
            },
            storage: StorageReport {
                filesystems: vec![FilesystemInfo {
                    mount_point: "/mnt/<script>x</script>".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            ..Default::default()
        };

        let html = render_report(&report);
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
    }
}
