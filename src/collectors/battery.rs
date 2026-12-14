use std::path::Path;

use crate::model::{AcAdapterInfo, BatteryInfo, PowerReport};
use crate::sysfs::{read_trimmed, read_u64, saturating_pct, sorted_dir_entries};

fn round_one_decimal(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}

fn compute_watt_hours(
    energy_uwh: Option<u64>,
    charge_uah: Option<u64>,
    voltage_uv: Option<u64>,
) -> Option<f64> {
    if let Some(e) = energy_uwh.filter(|&v| v > 0) {
        return Some(round_one_decimal(e as f64 / 1_000_000.0));
    }
    match (charge_uah, voltage_uv) {
        (Some(c), Some(v)) if c > 0 && v > 0 => Some(round_one_decimal(
            (c as f64 * v as f64) / 1_000_000_000_000.0,
        )),
        _ => None,
    }
}

fn compute_watts_now(ps_dir: &Path, voltage_uv: Option<u64>) -> Option<f64> {
    if let Some(pw) = read_u64(&ps_dir.join("power_now")).filter(|&v| v > 0) {
        return Some(round_one_decimal(pw as f64 / 1_000_000.0));
    }
    match (read_u64(&ps_dir.join("current_now")), voltage_uv) {
        (Some(cur), Some(v)) if cur > 0 && v > 0 => Some(round_one_decimal(
            (cur as f64 * v as f64) / 1_000_000_000_000.0,
        )),
        _ => None,
    }
}

/// Collect battery and AC adapter telemetry under `<sys_root>/class/power_supply`.
pub fn collect_from(sys_root: &Path) -> Result<PowerReport, String> {
    let ps_dir = sys_root.join("class/power_supply");
    let mut report = PowerReport::default();

    for entry in sorted_dir_entries(&ps_dir, |_, p| p.is_dir()) {
        let name = entry
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let ps_type = read_trimmed(&entry.join("type")).unwrap_or_default();

        if ps_type == "Battery" || name.starts_with("BAT") {
            let energy_full_uwh = read_u64(&entry.join("energy_full"));
            let energy_full_design_uwh = read_u64(&entry.join("energy_full_design"));
            let energy_now_uwh = read_u64(&entry.join("energy_now"));
            let charge_full_uah = read_u64(&entry.join("charge_full"));
            let charge_full_design_uah = read_u64(&entry.join("charge_full_design"));
            let charge_now_uah = read_u64(&entry.join("charge_now"));
            let voltage_uv = read_u64(&entry.join("voltage_now"));

            let capacity_percent = read_u64(&entry.join("capacity")).map(|c| c.min(100) as u8);
            let watt_hours_design =
                compute_watt_hours(energy_full_uwh, charge_full_uah, voltage_uv);
            let watt_hours_now = compute_watt_hours(energy_now_uwh, charge_now_uah, voltage_uv);
            let watts_now = compute_watts_now(&entry, voltage_uv);

            let health_percent = match (energy_full_uwh, energy_full_design_uwh) {
                (Some(full), Some(design)) if design > 0 => Some(saturating_pct(full, design)),
                _ => match (charge_full_uah, charge_full_design_uah) {
                    (Some(full), Some(design)) if design > 0 => Some(saturating_pct(full, design)),
                    _ => None,
                },
            };
            let cycle_count = read_u64(&entry.join("cycle_count"));

            report.batteries.push(BatteryInfo {
                name,
                status: read_trimmed(&entry.join("status")).unwrap_or_else(|| "Unknown".into()),
                capacity_percent,
                energy_full_uwh,
                energy_now_uwh,
                charge_full_uah,
                charge_now_uah,
                voltage_uv,
                watt_hours_design,
                watt_hours_now,
                watts_now,
                technology: read_trimmed(&entry.join("technology")),
                model: read_trimmed(&entry.join("model_name")),
                manufacturer: read_trimmed(&entry.join("manufacturer")),
                health_percent,
                cycle_count,
            });
        } else if ps_type == "Mains"
            || name.starts_with("AC")
            || name.starts_with("ADP")
            || name.starts_with("line")
        {
            let online = read_u64(&entry.join("online")).unwrap_or(0) == 1;
            report.ac_adapters.push(AcAdapterInfo { name, online });
        }
    }

    Ok(report)
}

/// Collect battery and AC adapter telemetry from `/sys`.
pub fn collect() -> Result<PowerReport, String> {
    collect_from(Path::new("/sys"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_battery_energy_and_charge_variants() {
        let root = TestRoot::new("battery");

        // Energy-based battery
        root.write("class/power_supply/BAT0/type", "Battery\n");
        root.write("class/power_supply/BAT0/status", "Discharging\n");
        root.write("class/power_supply/BAT0/capacity", "75\n");
        root.write("class/power_supply/BAT0/energy_full", "50000000\n");
        root.write("class/power_supply/BAT0/energy_full_design", "60000000\n");
        root.write("class/power_supply/BAT0/energy_now", "37500000\n");
        root.write("class/power_supply/BAT0/power_now", "12500000\n");
        root.write("class/power_supply/BAT0/cycle_count", "142\n");
        root.write("class/power_supply/BAT0/technology", "Li-poly\n");

        // Charge-based battery (charge_full * voltage_now)
        root.write("class/power_supply/BAT1/type", "Battery\n");
        root.write("class/power_supply/BAT1/status", "Full\n");
        root.write("class/power_supply/BAT1/capacity", "100\n");
        root.write("class/power_supply/BAT1/charge_full", "4000000\n");
        root.write("class/power_supply/BAT1/charge_now", "4000000\n");
        root.write("class/power_supply/BAT1/voltage_now", "11400000\n");
        root.write("class/power_supply/BAT1/current_now", "1000000\n");

        // AC adapter
        root.write("class/power_supply/AC/type", "Mains\n");
        root.write("class/power_supply/AC/online", "1\n");

        let power = collect_from(root.path()).expect("power collection succeeds");
        assert_eq!(power.batteries.len(), 2);
        assert_eq!(power.batteries[0].watt_hours_design, Some(50.0));
        assert_eq!(power.batteries[0].watt_hours_now, Some(37.5));
        assert_eq!(power.batteries[0].watts_now, Some(12.5));
        assert_eq!(power.batteries[0].health_percent, Some(83));
        assert_eq!(power.batteries[0].cycle_count, Some(142));

        assert_eq!(power.batteries[1].watt_hours_design, Some(45.6));
        assert_eq!(power.batteries[1].watts_now, Some(11.4));

        assert_eq!(power.ac_adapters.len(), 1);
        assert_eq!(power.ac_adapters[0].name, "AC");
        assert!(power.ac_adapters[0].online);
    }
}
