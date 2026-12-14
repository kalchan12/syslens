use std::path::Path;

use crate::model::UsbDevice;
use crate::sysfs::{read_trimmed, sorted_dir_entries, IdsDb};

const DEFAULT_USB_IDS_PATHS: &[&str] = &[
    "/usr/share/hwdata/usb.ids",
    "/usr/share/misc/usb.ids",
    "/usr/share/usbutils/usb.ids",
    "/var/lib/usbutils/usb.ids",
];

/// Collect USB devices under `<sys_root>/bus/usb/devices` using the first available `usb.ids` file.
pub fn collect_from_with_ids(
    sys_root: &Path,
    usb_ids_paths: &[&Path],
) -> Result<Vec<UsbDevice>, String> {
    let usb_dir = sys_root.join("bus/usb/devices");
    if !usb_dir.is_dir() {
        return Ok(Vec::new());
    }

    let db = IdsDb::load(usb_ids_paths);
    let device_paths = sorted_dir_entries(&usb_dir, |_, path| {
        path.join("idVendor").exists() && path.join("idProduct").exists()
    });

    let mut devices = Vec::with_capacity(device_paths.len());
    for dev_path in device_paths {
        let bus = read_trimmed(&dev_path.join("busnum")).unwrap_or_default();
        let device = read_trimmed(&dev_path.join("devnum")).unwrap_or_default();
        let vendor_id = read_trimmed(&dev_path.join("idVendor")).unwrap_or_default();
        let product_id = read_trimmed(&dev_path.join("idProduct")).unwrap_or_default();
        let product = read_trimmed(&dev_path.join("product"));
        let manufacturer = read_trimmed(&dev_path.join("manufacturer"));
        let speed_mbps = read_trimmed(&dev_path.join("speed"));
        let usb_version = read_trimmed(&dev_path.join("version"));

        let vid_num = u16::from_str_radix(&vendor_id, 16).ok();
        let pid_num = u16::from_str_radix(&product_id, 16).ok();
        let (db_vendor, db_product) = match (vid_num, pid_num) {
            (Some(v), Some(p)) => db.lookup(v, p),
            _ => (None, None),
        };

        let mfg = manufacturer.as_deref().or(db_vendor);
        let prod = product.as_deref().or(db_product);
        let description = match (mfg, prod) {
            (Some(m), Some(p)) => format!("{m} {p}"),
            (None, Some(p)) => p.to_string(),
            (Some(m), None) => m.to_string(),
            (None, None) => format!("{vendor_id}:{product_id}"),
        };

        devices.push(UsbDevice {
            bus,
            device,
            vendor_id,
            product_id,
            description,
            speed_mbps,
            usb_version,
        });
    }

    Ok(devices)
}

/// Collect USB devices under `<sys_root>/bus/usb/devices` without external ID tables.
pub fn collect_from(sys_root: &Path) -> Result<Vec<UsbDevice>, String> {
    collect_from_with_ids(sys_root, &[])
}

/// Collect USB devices from `/sys`.
pub fn collect() -> Result<Vec<UsbDevice>, String> {
    let paths: Vec<&Path> = DEFAULT_USB_IDS_PATHS.iter().map(Path::new).collect();
    collect_from_with_ids(Path::new("/sys"), &paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_usb_from_synthetic_sysfs() {
        let root = TestRoot::new("usb");
        let sys_root = root.mkdir("sys");
        let ids_path = root.write("usb.ids", "1234  Acme Corp\n\tabcd  Widget Dongle\n");

        root.write("sys/bus/usb/devices/1-1/busnum", "1\n");
        root.write("sys/bus/usb/devices/1-1/devnum", "2\n");
        root.write("sys/bus/usb/devices/1-1/idVendor", "046d\n");
        root.write("sys/bus/usb/devices/1-1/idProduct", "c534\n");
        root.write("sys/bus/usb/devices/1-1/manufacturer", "Logitech\n");
        root.write("sys/bus/usb/devices/1-1/product", "USB Receiver\n");
        root.write("sys/bus/usb/devices/1-1/speed", "12\n");
        root.write("sys/bus/usb/devices/1-1/version", " 2.00\n");

        root.write("sys/bus/usb/devices/1-2/busnum", "1\n");
        root.write("sys/bus/usb/devices/1-2/devnum", "3\n");
        root.write("sys/bus/usb/devices/1-2/idVendor", "1234\n");
        root.write("sys/bus/usb/devices/1-2/idProduct", "abcd\n");

        root.write("sys/bus/usb/devices/1-3/busnum", "1\n");
        root.write("sys/bus/usb/devices/1-3/devnum", "4\n");
        root.write("sys/bus/usb/devices/1-3/idVendor", "9999\n");
        root.write("sys/bus/usb/devices/1-3/idProduct", "0001\n");

        root.write("sys/bus/usb/devices/1-1:1.0/bInterfaceClass", "03\n");

        let devices = collect_from_with_ids(&sys_root, &[ids_path.as_path()])
            .expect("usb collection succeeds");
        assert_eq!(devices.len(), 3);
        assert_eq!(devices[0].vendor_id, "046d");
        assert_eq!(devices[0].product_id, "c534");
        assert_eq!(devices[0].description, "Logitech USB Receiver");
        assert_eq!(devices[0].speed_mbps.as_deref(), Some("12"));
        assert_eq!(devices[0].usb_version.as_deref(), Some("2.00"));

        assert_eq!(devices[1].description, "Acme Corp Widget Dongle");
        assert_eq!(devices[2].description, "9999:0001");
        assert_eq!(devices[2].speed_mbps, None);
    }
}
