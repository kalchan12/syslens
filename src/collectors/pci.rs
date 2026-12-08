use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::model::PciDevice;
use crate::sysfs::{read_trimmed, sorted_dir_entries};

const DEFAULT_PCI_IDS_PATHS: &[&str] = &[
    "/usr/share/hwdata/pci.ids",
    "/usr/share/misc/pci.ids",
    "/usr/share/pci.ids",
    "/var/lib/pciutils/pci.ids",
];

fn hex_u16(s: &str) -> u16 {
    u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0)
}

fn hex_u32(s: &str) -> u32 {
    u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0)
}

/// Map a 24-bit PCI class code (`0xBBSSPP`) to a human-readable class description.
pub fn class_name(class: u32) -> String {
    let base = (class >> 16) as u8;
    let sub = ((class >> 8) & 0xff) as u8;
    let prog = (class & 0xff) as u8;

    let base_name = match base {
        0x00 => "Unclassified",
        0x01 => "Mass storage controller",
        0x02 => "Network controller",
        0x03 => "Display controller",
        0x04 => "Multimedia controller",
        0x05 => "Memory controller",
        0x06 => "Bridge",
        0x07 => "Communication controller",
        0x08 => "Generic system peripheral",
        0x09 => "Input device controller",
        0x0a => "Docking station",
        0x0b => "Processor",
        0x0c => "Serial bus controller",
        0x0d => "Wireless controller",
        0x0e => "Intelligent controller",
        0x0f => "Satellite communications controller",
        0x10 => "Encryption controller",
        0x11 => "Signal processing controller",
        0x12 => "Processing accelerators",
        0x13 => "Non-essential instrumentation",
        0x14 => "CXL",
        0x40 => "Coherent accelerator",
        0xff => "Unassigned class",
        _ => return format!("Class {base:02x}"),
    };

    let sub_name = match (base, sub) {
        (0x01, 0x00) => "SCSI storage controller",
        (0x01, 0x01) => "IDE interface",
        (0x01, 0x02) => "Floppy disk controller",
        (0x01, 0x03) => "IPI bus controller",
        (0x01, 0x04) => "RAID bus controller",
        (0x01, 0x05) => "ATA compatible controller",
        (0x01, 0x06) => "Serial ATA controller",
        (0x01, 0x07) => "Serial Attached SCSI controller",
        (0x01, 0x08) => "Non-Volatile memory controller",
        (0x02, 0x00) => "Ethernet controller",
        (0x02, 0x01) => "Token ring network controller",
        (0x02, 0x02) => "FDDI network controller",
        (0x02, 0x03) => "ATM network controller",
        (0x02, 0x04) => "ISDN controller",
        (0x02, 0x05) => "WorldFip controller",
        (0x02, 0x06) => "PICMG controller",
        (0x02, 0x07) => "Infiniband controller",
        (0x02, 0x08) => "Fabric controller",
        (0x03, 0x00) => "VGA compatible controller",
        (0x03, 0x01) => "XGA compatible controller",
        (0x03, 0x02) => "3D controller",
        (0x03, 0x03) => "Display controller",
        (0x04, 0x00) => "Video device",
        (0x04, 0x01) | (0x04, 0x03) => "Audio device",
        (0x04, 0x02) => "Computer telephony device",
        (0x06, 0x00) => "Host bridge",
        (0x06, 0x01) => "ISA bridge",
        (0x06, 0x02) => "EISA bridge",
        (0x06, 0x03) => "MicroChannel bridge",
        (0x06, 0x04) => "PCI bridge",
        (0x06, 0x05) => "PCMCIA bridge",
        (0x06, 0x06) => "NuBus bridge",
        (0x06, 0x07) => "CardBus bridge",
        (0x06, 0x08) => "RACEway bridge",
        (0x06, 0x09) => "PCI to PCI bridge",
        (0x06, 0x0a) => "InfiniBand to PCI host bridge",
        (0x07, 0x00) => "Serial controller",
        (0x07, 0x01) => "Parallel controller",
        (0x07, 0x02) => "Multiport serial controller",
        (0x07, 0x03) => "Modem",
        (0x07, 0x04) => "IEEE 1284 controller",
        (0x07, 0x05) => "Smart card",
        (0x08, 0x00) => "PIC",
        (0x08, 0x01) => "DMA controller",
        (0x08, 0x02) => "Timer",
        (0x08, 0x03) => "RTC",
        (0x08, 0x04) => "Generic PCI Hotplug controller",
        (0x08, 0x05) => "SD host controller",
        (0x08, 0x06) => "IOMMU",
        (0x08, 0x07) => "Performance counter",
        (0x0c, 0x00..=0x09) => "USB controller",
        (0x0c, 0x10..=0x12) => "SMBus",
        (0x11, 0x00) => "DPIO",
        (0x11, 0x01) => "Performance counters",
        (0x11, 0x02) => "Communication synchronizer",
        (0x11, 0x03) => "Signal processing management",
        (0x11, 0x04) => "Signal processing accelerator",
        _ => return base_name.to_string(),
    };

    let prog_detail: Option<&str> = match (base, sub) {
        (0x0c, 0x03) if prog == 0x00 => Some("Universal Host Controller Interface (UHCI)"),
        (0x0c, 0x03) if prog == 0x10 => Some("Open Host Controller Interface (OHCI)"),
        (0x0c, 0x03) if prog == 0x20 => Some("Enhanced Host Controller Interface (EHCI)"),
        (0x0c, 0x03) if prog == 0x30 || prog == 0x40 => Some("xHCI"),
        (0x0c, 0x03) if prog == 0x80 => Some("USB host controller"),
        (0x01, 0x01) if prog == 0x8a => Some("PIATA (parallel transport)"),
        (0x01, 0x05) if prog == 0x20 => Some("Single DMA"),
        (0x01, 0x05) if prog == 0x30 => Some("Chained DMA"),
        (0x01, 0x06) if prog == 0x01 => Some("AHCI 1.0"),
        (0x06, 0x04) if prog == 0x00 => Some("Subtractive decode"),
        (0x06, 0x04) if prog == 0x01 => Some("Half bridge"),
        (0x06, 0x04) if prog == 0x80 => Some("Normal decode"),
        _ => None,
    };

    match prog_detail {
        Some(detail) => format!("{sub_name} ({detail})"),
        None => sub_name.to_string(),
    }
}

struct PciDb {
    vendors: HashMap<u16, (String, HashMap<u16, String>)>,
}

impl PciDb {
    fn load(paths: &[&Path]) -> Self {
        let mut db = PciDb {
            vendors: HashMap::new(),
        };

        for path in paths {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    db.parse(&content);
                }
                break;
            }
        }

        db
    }

    fn parse(&mut self, content: &str) {
        let mut current_vendor: Option<u16> = None;

        for line in content.lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            if !line.starts_with('\t') {
                if let Some((id_str, name)) = line.split_once(|c: char| c.is_whitespace()) {
                    if let Ok(vid) = u16::from_str_radix(id_str, 16) {
                        let name = name.trim().to_string();
                        if !name.is_empty() {
                            self.vendors.insert(vid, (name, HashMap::new()));
                            current_vendor = Some(vid);
                        }
                    }
                }
            } else if !line.starts_with("\t\t") {
                if let Some(vid) = current_vendor {
                    let trimmed = line.trim_start_matches('\t');
                    if let Some((id_str, name)) = trimmed.split_once(|c: char| c.is_whitespace()) {
                        if let Ok(did) = u16::from_str_radix(id_str, 16) {
                            let name = name.trim().to_string();
                            if !name.is_empty() {
                                if let Some((_, devices)) = self.vendors.get_mut(&vid) {
                                    devices.insert(did, name);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn lookup(&self, vendor_id: u16, device_id: u16) -> (Option<&str>, Option<&str>) {
        let vname = self.vendors.get(&vendor_id).map(|(name, _)| name.as_str());
        let dname = self
            .vendors
            .get(&vendor_id)
            .and_then(|(_, devices)| devices.get(&device_id))
            .map(|s| s.as_str());
        (vname, dname)
    }
}

/// Collect PCI devices from `<sys_root>/bus/pci/devices` using the first available `pci.ids` file.
pub fn collect_from(sys_root: &Path, pci_ids_paths: &[&Path]) -> Result<Vec<PciDevice>, String> {
    let pci_dir = sys_root.join("bus/pci/devices");
    if !pci_dir.is_dir() {
        return Ok(Vec::new());
    }

    let db = PciDb::load(pci_ids_paths);
    let device_paths = sorted_dir_entries(&pci_dir, |_, _| true);
    let mut devices = Vec::with_capacity(device_paths.len());

    for dev_path in device_paths {
        let dev_name = dev_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let slot = dev_name
            .strip_prefix("0000:")
            .unwrap_or(&dev_name)
            .to_string();

        let vendor_id = hex_u16(&read_trimmed(&dev_path.join("vendor")).unwrap_or_default());
        let device_id = hex_u16(&read_trimmed(&dev_path.join("device")).unwrap_or_default());
        let class_id = hex_u32(&read_trimmed(&dev_path.join("class")).unwrap_or_default());
        let link_speed = read_trimmed(&dev_path.join("current_link_speed"));
        let link_width = read_trimmed(&dev_path.join("current_link_width"));

        let class_desc = class_name(class_id);
        let (vname, dname) = db.lookup(vendor_id, device_id);
        let description = match (vname, dname) {
            (Some(vn), Some(dn)) => format!("{class_desc}: {vn} {dn}"),
            (Some(vn), None) => format!("{class_desc}: {vn} [{vendor_id:04x}:{device_id:04x}]"),
            (None, _) => format!("{class_desc} [{vendor_id:04x}:{device_id:04x}]"),
        };

        devices.push(PciDevice {
            slot,
            vendor_id,
            device_id,
            class_id,
            class_name: class_desc,
            description,
            link_speed,
            link_width,
        });
    }

    Ok(devices)
}

/// Collect PCI devices from `/sys`.
pub fn collect() -> Result<Vec<PciDevice>, String> {
    let paths: Vec<&Path> = DEFAULT_PCI_IDS_PATHS.iter().map(Path::new).collect();
    collect_from(Path::new("/sys"), &paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_class_name() {
        assert_eq!(class_name(0x010601), "Serial ATA controller (AHCI 1.0)");
        assert_eq!(class_name(0x020000), "Ethernet controller");
        assert_eq!(class_name(0x030000), "VGA compatible controller");
        assert_eq!(class_name(0x0c0330), "USB controller (xHCI)");
    }

    #[test]
    fn test_hex_parsing() {
        assert_eq!(hex_u16("0x10de"), 0x10de);
        assert_eq!(hex_u16("8086"), 0x8086);
        assert_eq!(hex_u32("0x030000"), 0x030000);
    }

    #[test]
    fn test_pci_db_parse_and_lookup() {
        let mock_pci_ids = "\
# Sample comment
8086  Intel Corporation
\t1234  Ethernet Controller I225-V
10de  NVIDIA Corporation
\t2504  GA106 [GeForce RTX 3060 Lite Hash Rate]
";
        let mut db = PciDb {
            vendors: HashMap::new(),
        };
        db.parse(mock_pci_ids);

        assert_eq!(
            db.lookup(0x8086, 0x1234),
            (
                Some("Intel Corporation"),
                Some("Ethernet Controller I225-V")
            )
        );
        assert_eq!(
            db.lookup(0x10de, 0x2504),
            (
                Some("NVIDIA Corporation"),
                Some("GA106 [GeForce RTX 3060 Lite Hash Rate]")
            )
        );
        assert_eq!(db.lookup(0x9999, 0x0001), (None, None));
    }

    #[test]
    fn test_collect_pci_from_synthetic_sysfs() {
        let root = TestRoot::new("pci");
        let sys_root = root.mkdir("sys");
        let ids_path = root.write(
            "pci.ids",
            "8086  Intel Corporation\n\t5678  Iris Xe Graphics\n",
        );

        root.write("sys/bus/pci/devices/0000:00:02.0/vendor", "0x8086\n");
        root.write("sys/bus/pci/devices/0000:00:02.0/device", "0x5678\n");
        root.write("sys/bus/pci/devices/0000:00:02.0/class", "0x030000\n");
        root.write(
            "sys/bus/pci/devices/0000:00:02.0/current_link_speed",
            "8.0 GT/s PCIe\n",
        );
        root.write(
            "sys/bus/pci/devices/0000:00:02.0/current_link_width",
            "16\n",
        );

        let devices =
            collect_from(&sys_root, &[ids_path.as_path()]).expect("pci collection succeeds");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].slot, "00:02.0");
        assert_eq!(devices[0].vendor_id, 0x8086);
        assert_eq!(devices[0].device_id, 0x5678);
        assert_eq!(devices[0].link_speed.as_deref(), Some("8.0 GT/s PCIe"));
        assert_eq!(devices[0].link_width.as_deref(), Some("16"));
        assert_eq!(
            devices[0].description,
            "VGA compatible controller: Intel Corporation Iris Xe Graphics"
        );
    }
}
