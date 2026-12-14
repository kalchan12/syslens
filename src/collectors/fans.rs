use std::path::Path;

use crate::model::FanSensor;
use crate::sysfs::{hwmon_chip_name, read_trimmed, read_u32, sorted_dir_entries};

/// Collect hwmon fan sensors under `sys_root`.
pub fn collect_from(sys_root: &Path) -> Result<Vec<FanSensor>, String> {
    let mut fans = Vec::new();
    let hwmon_dir = sys_root.join("class/hwmon");

    for hw in sorted_dir_entries(&hwmon_dir, |name, _| name.starts_with("hwmon")) {
        let chip = hwmon_chip_name(&hw);

        let inputs = sorted_dir_entries(&hw, |name, _| {
            name.starts_with("fan") && name.ends_with("_input")
        });

        for input_path in inputs {
            let Some(rpm) = read_u32(&input_path) else {
                continue;
            };

            let fname = input_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("fan");
            let sensor = fname.strip_suffix("_input").unwrap_or(fname).to_string();
            let label = read_trimmed(&input_path.with_file_name(format!("{sensor}_label")));
            let name = label.unwrap_or_else(|| format!("Fan {}", fans.len() + 1));

            fans.push(FanSensor {
                chip: chip.clone(),
                sensor,
                name,
                rpm,
            });
        }
    }

    Ok(fans)
}

/// Collect fan sensors from `/sys`.
pub fn collect() -> Result<Vec<FanSensor>, String> {
    collect_from(Path::new("/sys"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_fans_from_synthetic_sysfs() {
        let root = TestRoot::new("fans");
        root.write("class/hwmon/hwmon1/fan1_input", "1850\n");
        root.write("class/hwmon/hwmon1/fan1_label", "CPU Fan\n");
        root.write("class/hwmon/hwmon1/fan2_input", "920\n");
        root.write("class/hwmon/hwmon1/fan3_input", "not_a_number\n");
        root.write("class/hwmon/hwmon2/name", "nct6775\n");
        root.write("class/hwmon/hwmon2/fan1_input", "0\n");

        let fans = collect_from(root.path()).expect("fans collection succeeds");
        assert_eq!(fans.len(), 3);
        assert_eq!(fans[0].chip, "hwmon1");
        assert_eq!(fans[0].sensor, "fan1");
        assert_eq!(fans[0].name, "CPU Fan");
        assert_eq!(fans[0].rpm, 1850);

        assert_eq!(fans[1].sensor, "fan2");
        assert_eq!(fans[1].name, "Fan 2");
        assert_eq!(fans[1].rpm, 920);

        assert_eq!(fans[2].chip, "nct6775");
        assert_eq!(fans[2].rpm, 0);
    }
}
