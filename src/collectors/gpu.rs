use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::model::{GpuInfo, PciDevice};
use crate::sysfs::{read_trimmed, read_u64, sorted_dir_entries};

fn is_drm_card_dir(name: &str, path: &Path) -> bool {
    path.is_dir()
        && !name.contains('-')
        && name
            .strip_prefix("card")
            .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

fn parse_uevent_fields(path: &Path) -> (Option<String>, Option<String>) {
    let Ok(content) = fs::read_to_string(path) else {
        return (None, None);
    };
    let mut slot = None;
    let mut driver = None;
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("PCI_SLOT_NAME=") {
            let trimmed = val.trim();
            slot = Some(trimmed.strip_prefix("0000:").unwrap_or(trimmed).to_string());
        } else if let Some(val) = line.strip_prefix("DRIVER=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                driver = Some(trimmed.to_string());
            }
        }
    }
    (slot, driver)
}

struct DrmCardMeta {
    card: String,
    vendor_id: Option<String>,
    device_id: Option<String>,
    driver: Option<String>,
    vram_mb: Option<u64>,
    link_speed: Option<String>,
    link_width: Option<String>,
}

/// Collect GPU adapters by correlating PCI display controllers with `<sys_root>/class/drm/card*`.
pub fn collect_from(sys_root: &Path, pci_devices: &[PciDevice]) -> Result<Vec<GpuInfo>, String> {
    let drm_dir = sys_root.join("class/drm");
    let mut drm_by_slot: HashMap<String, DrmCardMeta> = HashMap::new();
    let mut unmatched_drm: Vec<DrmCardMeta> = Vec::new();

    for card_path in sorted_dir_entries(&drm_dir, is_drm_card_dir) {
        let card_name = card_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let dev_dir = card_path.join("device");
        let (slot, driver) = parse_uevent_fields(&dev_dir.join("uevent"));
        let vram_mb = read_u64(&dev_dir.join("mem_info_vram_total")).map(|b| b / 1_048_576);
        let meta = DrmCardMeta {
            card: card_name,
            vendor_id: read_trimmed(&dev_dir.join("vendor")),
            device_id: read_trimmed(&dev_dir.join("device")),
            driver,
            vram_mb,
            link_speed: read_trimmed(&dev_dir.join("current_link_speed"))
                .filter(|s| !s.eq_ignore_ascii_case("unknown")),
            link_width: read_trimmed(&dev_dir.join("current_link_width"))
                .filter(|w| !w.eq_ignore_ascii_case("unknown") && w != "0" && w != "255"),
        };

        if let Some(s) = slot {
            drm_by_slot.insert(s, meta);
        } else {
            unmatched_drm.push(meta);
        }
    }

    let mut gpus: Vec<GpuInfo> = pci_devices
        .iter()
        .filter(|p| (p.class_id >> 16) == 0x03)
        .map(|p| {
            let drm = drm_by_slot.remove(&p.slot);
            GpuInfo {
                slot: Some(p.slot.clone()),
                card: drm.as_ref().map(|d| d.card.clone()),
                description: p.description.clone(),
                vendor_id: drm
                    .as_ref()
                    .and_then(|d| d.vendor_id.clone())
                    .or_else(|| Some(format!("0x{:04x}", p.vendor_id))),
                device_id: drm
                    .as_ref()
                    .and_then(|d| d.device_id.clone())
                    .or_else(|| Some(format!("0x{:04x}", p.device_id))),
                driver: drm.as_ref().and_then(|d| d.driver.clone()),
                vram_mb: drm.as_ref().and_then(|d| d.vram_mb),
                link_speed: p
                    .link_speed
                    .clone()
                    .or_else(|| drm.as_ref().and_then(|d| d.link_speed.clone())),
                link_width: p
                    .link_width
                    .clone()
                    .or_else(|| drm.as_ref().and_then(|d| d.link_width.clone())),
            }
        })
        .collect();

    for (_, meta) in drm_by_slot {
        let desc = match (&meta.vendor_id, &meta.device_id) {
            (Some(v), Some(d)) => format!("DRM Display Adapter [{v}:{d}]"),
            _ => format!("DRM Display Adapter ({})", meta.card),
        };
        gpus.push(GpuInfo {
            slot: None,
            card: Some(meta.card),
            description: desc,
            vendor_id: meta.vendor_id,
            device_id: meta.device_id,
            driver: meta.driver,
            vram_mb: meta.vram_mb,
            link_speed: meta.link_speed,
            link_width: meta.link_width,
        });
    }

    for meta in unmatched_drm {
        let desc = match (&meta.vendor_id, &meta.device_id) {
            (Some(v), Some(d)) => format!("DRM Display Adapter [{v}:{d}]"),
            _ => format!("DRM Display Adapter ({})", meta.card),
        };
        gpus.push(GpuInfo {
            slot: None,
            card: Some(meta.card),
            description: desc,
            vendor_id: meta.vendor_id,
            device_id: meta.device_id,
            driver: meta.driver,
            vram_mb: meta.vram_mb,
            link_speed: meta.link_speed,
            link_width: meta.link_width,
        });
    }

    Ok(gpus)
}

/// Collect GPU adapters from `/sys` and system PCI devices.
pub fn collect(pci_devices: &[PciDevice]) -> Result<Vec<GpuInfo>, String> {
    collect_from(Path::new("/sys"), pci_devices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_gpu_matches_pci_and_drm_vram() {
        let root = TestRoot::new("gpu");
        let sys_root = root.mkdir("sys");

        root.write(
            "sys/class/drm/card0/device/uevent",
            "DRIVER=amdgpu\nPCI_SLOT_NAME=0000:03:00.0\n",
        );
        root.write("sys/class/drm/card0/device/vendor", "0x1002\n");
        root.write("sys/class/drm/card0/device/device", "0x73df\n");
        root.write(
            "sys/class/drm/card0/device/mem_info_vram_total",
            "8589934592\n",
        );
        // Connector directory must not be treated as a card
        root.mkdir("sys/class/drm/card0-DP-1");

        let pci = vec![PciDevice {
            slot: "03:00.0".into(),
            vendor_id: 0x1002,
            device_id: 0x73df,
            class_id: 0x030000,
            class_name: "VGA compatible controller".into(),
            description: "VGA compatible controller: AMD Radeon RX 6700 XT".into(),
            driver: Some("amdgpu".into()),
            link_speed: Some("16.0 GT/s PCIe".into()),
            link_width: Some("16".into()),
        }];

        let gpus = collect_from(&sys_root, &pci).expect("gpu collect succeeds");
        assert_eq!(gpus.len(), 1);
        assert_eq!(gpus[0].card.as_deref(), Some("card0"));
        assert_eq!(gpus[0].driver.as_deref(), Some("amdgpu"));
        assert_eq!(gpus[0].vram_mb, Some(8192));
        assert_eq!(gpus[0].link_speed.as_deref(), Some("16.0 GT/s PCIe"));
    }
}
