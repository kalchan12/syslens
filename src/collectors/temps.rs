use std::path::Path;

use crate::model::{HwmonTemp, TempsReport, ThermalZone};
use crate::sysfs::{hwmon_chip_name, read_i64, read_trimmed, sorted_dir_entries};

/// Convert millidegrees Celsius into rounded degrees Celsius (`0.1` precision).
pub fn millideg_to_celsius(millideg: i64) -> f64 {
    (millideg as f64 / 100.0).round() / 10.0
}

/// Format degrees Celsius with one decimal place (matches legacy `45.6` representation).
pub fn format_celsius(millideg: i64) -> String {
    let int_part = millideg / 1000;
    let frac_part = (millideg.abs() % 1000) / 100;
    format!("{int_part}.{frac_part}")
}

/// Collect thermal zones and hwmon temperature sensors under `sys_root`.
pub fn collect_from(sys_root: &Path) -> Result<TempsReport, String> {
    let mut report = TempsReport::default();

    let zone_dir = sys_root.join("class/thermal");
    for zone in sorted_dir_entries(&zone_dir, |name, _| name.starts_with("thermal_zone")) {
        let Some(temp_val) = read_i64(&zone.join("temp")) else {
            continue;
        };
        if temp_val <= 0 {
            continue;
        }
        let name = read_trimmed(&zone.join("type")).unwrap_or_default();
        report.zones.push(ThermalZone {
            name,
            celsius: millideg_to_celsius(temp_val),
        });
    }

    let hwmon_dir = sys_root.join("class/hwmon");
    for hw in sorted_dir_entries(&hwmon_dir, |name, _| name.starts_with("hwmon")) {
        let chip = hwmon_chip_name(&hw);

        let inputs = sorted_dir_entries(&hw, |name, _| {
            name.starts_with("temp") && name.ends_with("_input")
        });

        for input_path in inputs {
            let Some(temp_val) = read_i64(&input_path) else {
                continue;
            };
            if temp_val <= 0 {
                continue;
            }

            let fname = input_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("temp");
            let sensor = fname.strip_suffix("_input").unwrap_or(fname).to_string();
            let label = read_trimmed(&input_path.with_file_name(format!("{sensor}_label")));

            report.hwmon.push(HwmonTemp {
                chip: chip.clone(),
                sensor,
                label,
                celsius: millideg_to_celsius(temp_val),
            });
        }
    }

    Ok(report)
}

/// Collect temperature readings from `/sys`.
pub fn collect() -> Result<TempsReport, String> {
    collect_from(Path::new("/sys"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_millideg_conversions() {
        assert_eq!(format_celsius(45000), "45.0");
        assert_eq!(format_celsius(45678), "45.6");
        assert_eq!(format_celsius(0), "0.0");
        assert_eq!(format_celsius(-5200), "-5.2");
        assert!((millideg_to_celsius(45600) - 45.6).abs() < f64::EPSILON);
    }

    #[test]
    fn test_collect_from_synthetic_sysfs() {
        let root = TestRoot::new("temps");
        root.write("class/thermal/thermal_zone0/type", "x86_pkg_temp\n");
        root.write("class/thermal/thermal_zone0/temp", "48500\n");
        root.write("class/thermal/thermal_zone1/type", "invalid_zero\n");
        root.write("class/thermal/thermal_zone1/temp", "0\n");

        root.write("class/hwmon/hwmon0/temp1_input", "52300\n");
        root.write("class/hwmon/hwmon0/temp1_label", "Package id 0\n");
        root.write("class/hwmon/hwmon0/temp2_input", "41000\n");
        root.write("class/hwmon/hwmon1/name", "nvme\n");
        root.write("class/hwmon/hwmon1/temp1_input", "38500\n");

        let report = collect_from(root.path()).expect("temps collection succeeds");
        assert_eq!(report.zones.len(), 1);
        assert_eq!(report.zones[0].name, "x86_pkg_temp");
        assert!((report.zones[0].celsius - 48.5).abs() < f64::EPSILON);

        assert_eq!(report.hwmon.len(), 3);
        assert_eq!(report.hwmon[0].chip, "hwmon0");
        assert_eq!(report.hwmon[0].sensor, "temp1");
        assert_eq!(report.hwmon[0].label.as_deref(), Some("Package id 0"));
        assert!((report.hwmon[0].celsius - 52.3).abs() < f64::EPSILON);
        assert_eq!(report.hwmon[1].label, None);
        assert_eq!(report.hwmon[2].chip, "nvme");
        assert!((report.hwmon[2].celsius - 38.5).abs() < f64::EPSILON);
    }
}
