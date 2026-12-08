use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::{BacklightInfo, DisplayConnector, DisplaysReport};
use crate::sysfs::{read_trimmed, read_u64, saturating_pct, sorted_dir_entries};

/// Parse monitor product name (`0xFC` descriptor block) from raw 128+ byte EDID data.
pub fn parse_edid_monitor_name(edid: &[u8]) -> Option<String> {
    const EDID_HEADER: [u8; 8] = [0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
    if edid.len() < 128 || edid[..8] != EDID_HEADER {
        return None;
    }

    for offset in [54usize, 72, 90, 108] {
        let block = &edid[offset..offset + 18];
        if block[0] == 0x00 && block[1] == 0x00 && block[2] == 0x00 && block[3] == 0xfc {
            let text = String::from_utf8_lossy(&block[5..18]);
            let cleaned = text.trim_end_matches(['\n', '\r', ' ', '\0']).trim();
            if !cleaned.is_empty() {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

fn first_mode_line(path: &Path) -> Option<String> {
    let content = fs::read_to_string(path).ok()?;
    content
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

fn collect_xrandr_fallback() -> Vec<DisplayConnector> {
    if std::env::var_os("DISPLAY").is_none() {
        return Vec::new();
    }
    let Ok(out) = Command::new("xrandr").arg("--current").output() else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }

    let text = String::from_utf8_lossy(&out.stdout);
    let mut connectors = Vec::new();
    for line in text.lines() {
        let Some((name, rest)) = line.split_once(" connected") else {
            continue;
        };
        let resolution = rest
            .split_whitespace()
            .find(|tok| tok.contains('x') && tok.contains('+'))
            .and_then(|tok| tok.split('+').next())
            .map(str::to_string);

        connectors.push(DisplayConnector {
            name: name.trim().to_string(),
            status: "connected".into(),
            enabled: Some("enabled".into()),
            resolution,
            edid_present: false,
            monitor_name: None,
        });
    }
    connectors
}

/// Collect DRM connectors and backlight controls under `sys_root`.
pub fn collect_from(sys_root: &Path, allow_xrandr: bool) -> Result<DisplaysReport, String> {
    let mut report = DisplaysReport::default();

    let drm_dir = sys_root.join("class/drm");
    let connector_dirs = sorted_dir_entries(&drm_dir, |name, path| {
        path.is_dir() && name.starts_with("card") && name.contains('-')
    });

    for dir in connector_dirs {
        let raw_name = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let name = raw_name
            .split_once('-')
            .map(|(_, conn)| conn.to_string())
            .unwrap_or(raw_name);
        let status = read_trimmed(&dir.join("status")).unwrap_or_else(|| "unknown".into());
        let enabled = read_trimmed(&dir.join("enabled"));
        let resolution = first_mode_line(&dir.join("modes"));

        let edid_bytes = fs::read(dir.join("edid")).unwrap_or_default();
        let edid_present = !edid_bytes.is_empty();
        let monitor_name = parse_edid_monitor_name(&edid_bytes);

        if status == "connected" || edid_present || resolution.is_some() {
            report.connectors.push(DisplayConnector {
                name,
                status,
                enabled,
                resolution,
                edid_present,
                monitor_name,
            });
        }
    }

    if allow_xrandr && report.connectors.is_empty() {
        report.connectors = collect_xrandr_fallback();
    }

    let backlight_dir = sys_root.join("class/backlight");
    for bl in sorted_dir_entries(&backlight_dir, |_, p| p.is_dir()) {
        let name = bl
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let Some(brightness) = read_u64(&bl.join("brightness")) else {
            continue;
        };
        let max_brightness = read_u64(&bl.join("max_brightness")).unwrap_or(0);
        report.backlights.push(BacklightInfo {
            name,
            brightness,
            max_brightness,
            percent: saturating_pct(brightness, max_brightness),
        });
    }

    Ok(report)
}

/// Collect display connectors and backlights from `/sys` (with optional `xrandr` fallback).
pub fn collect() -> Result<DisplaysReport, String> {
    collect_from(Path::new("/sys"), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_displays_and_edid_from_synthetic_sysfs() {
        let root = TestRoot::new("displays");
        let sys_root = root.mkdir("sys");

        root.write("sys/class/drm/card0-DP-1/status", "connected\n");
        root.write("sys/class/drm/card0-DP-1/enabled", "enabled\n");
        root.write("sys/class/drm/card0-DP-1/modes", "2560x1440\n1920x1080\n");

        let mut edid = vec![0u8; 128];
        edid[..8].copy_from_slice(&[0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00]);
        edid[54..59].copy_from_slice(&[0x00, 0x00, 0x00, 0xfc, 0x00]);
        edid[59..68].copy_from_slice(b"DELL U272");
        edid[68] = b'\n';
        fs::write(sys_root.join("class/drm/card0-DP-1/edid"), &edid).expect("write edid");

        root.write("sys/class/drm/card0-HDMI-A-1/status", "disconnected\n");

        root.write("sys/class/backlight/intel_backlight/brightness", "500\n");
        root.write(
            "sys/class/backlight/intel_backlight/max_brightness",
            "1000\n",
        );

        let report = collect_from(&sys_root, false).expect("displays collect succeeds");
        assert_eq!(report.connectors.len(), 1);
        assert_eq!(report.connectors[0].name, "DP-1");
        assert_eq!(
            report.connectors[0].resolution.as_deref(),
            Some("2560x1440")
        );
        assert!(report.connectors[0].edid_present);
        assert_eq!(
            report.connectors[0].monitor_name.as_deref(),
            Some("DELL U272")
        );

        assert_eq!(report.backlights.len(), 1);
        assert_eq!(report.backlights[0].percent, 50);
    }
}
