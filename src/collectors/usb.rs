use std::path::Path;

use crate::model::UsbDevice;
use crate::sysfs::{read_trimmed, sorted_dir_entries};

/// Collect USB devices under `<sys_root>/bus/usb/devices`.
pub fn collect_from(sys_root: &Path) -> Result<Vec<UsbDevice>, String> {
    let usb_dir = sys_root.join("bus/usb/devices");
    if !usb_dir.is_dir() {
        return Ok(Vec::new());
    }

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

        let description = match (manufacturer, product) {
            (Some(mfg), Some(prod)) => format!("{mfg} {prod}"),
            (None, Some(prod)) => prod,
            (Some(mfg), None) => mfg,
            (None, None) => format!("{vendor_id}:{product_id}"),
        };

        devices.push(UsbDevice {
            bus,
            device,
            vendor_id,
            product_id,
            description,
            speed_mbps,
        });
    }

    Ok(devices)
}

/// Collect USB devices from `/sys`.
pub fn collect() -> Result<Vec<UsbDevice>, String> {
    collect_from(Path::new("/sys"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_usb_from_synthetic_sysfs() {
        let root = TestRoot::new("usb");
        root.write("bus/usb/devices/1-1/busnum", "1\n");
        root.write("bus/usb/devices/1-1/devnum", "2\n");
        root.write("bus/usb/devices/1-1/idVendor", "046d\n");
        root.write("bus/usb/devices/1-1/idProduct", "c534\n");
        root.write("bus/usb/devices/1-1/manufacturer", "Logitech\n");
        root.write("bus/usb/devices/1-1/product", "USB Receiver\n");
        root.write("bus/usb/devices/1-1/speed", "12\n");

        root.write("bus/usb/devices/1-2/busnum", "1\n");
        root.write("bus/usb/devices/1-2/devnum", "3\n");
        root.write("bus/usb/devices/1-2/idVendor", "1234\n");
        root.write("bus/usb/devices/1-2/idProduct", "abcd\n");

        root.write("bus/usb/devices/1-1:1.0/bInterfaceClass", "03\n");

        let devices = collect_from(root.path()).expect("usb collection succeeds");
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].vendor_id, "046d");
        assert_eq!(devices[0].product_id, "c534");
        assert_eq!(devices[0].description, "Logitech USB Receiver");
        assert_eq!(devices[0].speed_mbps.as_deref(), Some("12"));

        assert_eq!(devices[1].description, "1234:abcd");
        assert_eq!(devices[1].speed_mbps, None);
    }
}
