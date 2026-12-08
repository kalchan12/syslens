use std::fs;
use std::path::Path;

use crate::model::DmiReport;
use crate::sysfs::read_trimmed;

/// Collect DMI machine, motherboard, and BIOS/UEFI metadata under `sys_root`
/// without invoking `sudo dmidecode`.
pub fn collect_from(sys_root: &Path) -> Result<DmiReport, String> {
    let dmi_dir = sys_root.join("devices/virtual/dmi/id");
    let dt_path = sys_root.join("firmware/devicetree/base/model");

    let dt_model = fs::read(dt_path).ok().and_then(|bytes| {
        let s = String::from_utf8_lossy(&bytes).replace('\0', "");
        let trimmed = s.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    });

    let boot_mode = if sys_root.join("firmware/efi").is_dir() {
        "UEFI".to_string()
    } else {
        "Legacy BIOS".to_string()
    };

    Ok(DmiReport {
        product_name: read_trimmed(&dmi_dir.join("product_name")),
        sys_vendor: read_trimmed(&dmi_dir.join("sys_vendor")),
        product_family: read_trimmed(&dmi_dir.join("product_family")),
        product_uuid: read_trimmed(&dmi_dir.join("product_uuid")),
        dt_model,
        board_vendor: read_trimmed(&dmi_dir.join("board_vendor")),
        board_name: read_trimmed(&dmi_dir.join("board_name")),
        board_version: read_trimmed(&dmi_dir.join("board_version")),
        board_serial: read_trimmed(&dmi_dir.join("board_serial")),
        board_asset_tag: read_trimmed(&dmi_dir.join("board_asset_tag")),
        bios_vendor: read_trimmed(&dmi_dir.join("bios_vendor")),
        bios_version: read_trimmed(&dmi_dir.join("bios_version")),
        bios_date: read_trimmed(&dmi_dir.join("bios_date")),
        bios_release: read_trimmed(&dmi_dir.join("bios_release")),
        ec_firmware: read_trimmed(&dmi_dir.join("ec_firmware_release")),
        boot_mode,
    })
}

/// Collect DMI and firmware metadata from `/sys`.
pub fn collect() -> Result<DmiReport, String> {
    collect_from(Path::new("/sys"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_dmi_uefi_and_devicetree() {
        let root = TestRoot::new("dmi");
        root.write("devices/virtual/dmi/id/product_name", "ThinkPad X1\n");
        root.write("devices/virtual/dmi/id/sys_vendor", "LENOVO\n");
        root.write("devices/virtual/dmi/id/board_name", "21HM\n");
        root.write("devices/virtual/dmi/id/bios_vendor", "LENOVO\n");
        root.write("devices/virtual/dmi/id/bios_version", "N3XET50W\n");
        root.mkdir("firmware/efi");
        root.write("firmware/devicetree/base/model", "Mock Board\0");

        let dmi = collect_from(root.path()).expect("dmi collect succeeds");
        assert_eq!(dmi.product_name.as_deref(), Some("ThinkPad X1"));
        assert_eq!(dmi.sys_vendor.as_deref(), Some("LENOVO"));
        assert_eq!(dmi.board_name.as_deref(), Some("21HM"));
        assert_eq!(dmi.bios_version.as_deref(), Some("N3XET50W"));
        assert_eq!(dmi.dt_model.as_deref(), Some("Mock Board"));
        assert_eq!(dmi.boot_mode, "UEFI");
    }

    #[test]
    fn test_collect_dmi_legacy_bios_fallback() {
        let root = TestRoot::new("dmi_legacy");
        let dmi = collect_from(root.path()).expect("dmi collect succeeds");
        assert_eq!(dmi.boot_mode, "Legacy BIOS");
        assert_eq!(dmi.product_name, None);
    }
}
