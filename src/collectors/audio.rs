use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::{AudioPciDevice, AudioReport, PciDevice};
use crate::sysfs::read_trimmed;

fn is_audio_pci(p: &PciDevice) -> bool {
    let base = p.class_id >> 16;
    let sub = (p.class_id >> 8) & 0xff;
    if base == 0x04 && (sub == 0x01 || sub == 0x03) {
        return true;
    }
    let desc = &p.description;
    desc.contains("Audio") || desc.contains("HDMI") || desc.contains("HDA") || desc.contains("AC97")
}

fn parse_alsa_cards(content: &str) -> Vec<String> {
    let mut cards = Vec::new();
    for line in content.lines() {
        let trimmed = line.trim();
        // Card header lines begin with numeric card index, e.g. "0 [PCH ]: HDA-Intel - ..."
        if trimmed
            .split_whitespace()
            .next()
            .is_some_and(|tok| tok.bytes().all(|b| b.is_ascii_digit()))
        {
            cards.push(trimmed.to_string());
        }
    }
    cards
}

fn runtime_socket_exists(rel_path: &str) -> bool {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(|dir| Path::new(&dir).join(rel_path).exists())
        .unwrap_or(false)
}

fn count_pulse_sinks() -> Option<usize> {
    if !runtime_socket_exists("pulse/native") {
        return None;
    }
    let out = Command::new("pactl")
        .args(["list", "sinks", "short"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let count = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();
    Some(count)
}

fn count_pipewire_nodes() -> Option<usize> {
    if !runtime_socket_exists("pipewire-0") {
        return None;
    }
    let out = Command::new("pw-cli").arg("list-nodes").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let count = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains("node.name"))
        .count();
    Some(count)
}

/// Collect audio devices, ALSA cards, and optional PulseAudio/PipeWire counts.
pub fn collect_from(
    proc_root: &Path,
    pci_devices: &[PciDevice],
    probe_daemons: bool,
) -> Result<AudioReport, String> {
    let pci_audio = pci_devices
        .iter()
        .filter(|p| is_audio_pci(p))
        .map(|p| AudioPciDevice {
            slot: p.slot.clone(),
            description: p.description.clone(),
        })
        .collect();

    let asound_dir = proc_root.join("asound");
    let alsa_cards = fs::read_to_string(asound_dir.join("cards"))
        .map(|c| parse_alsa_cards(&c))
        .unwrap_or_default();
    let alsa_version = read_trimmed(&asound_dir.join("version"))
        .and_then(|s| s.lines().next().map(|l| l.trim().to_string()));

    let (pulse_sinks, pipewire_nodes) = if probe_daemons {
        (count_pulse_sinks(), count_pipewire_nodes())
    } else {
        (None, None)
    };

    Ok(AudioReport {
        pci_devices: pci_audio,
        alsa_cards,
        alsa_version,
        pulse_sinks,
        pipewire_nodes,
    })
}

/// Collect audio summary from `/proc/asound` and PCI devices.
pub fn collect(pci_devices: &[PciDevice]) -> Result<AudioReport, String> {
    collect_from(Path::new("/proc"), pci_devices, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_collect_audio_from_synthetic_proc() {
        let root = TestRoot::new("audio");
        root.write(
            "asound/cards",
            " 0 [PCH            ]: HDA-Intel - HDA Intel PCH\n                      HDA Intel PCH at 0xfe020000 irq 135\n",
        );
        root.write(
            "asound/version",
            "Advanced Linux Sound Architecture Driver Version k6.8.0.\n",
        );

        let pci = vec![
            PciDevice {
                slot: "00:1f.3".into(),
                vendor_id: 0x8086,
                device_id: 0x51c8,
                class_id: 0x040300,
                class_name: "Audio device".into(),
                description: "Audio device: Intel Corporation Alder Lake PCH-P High Definition Audio Controller".into(),
                link_speed: None,
                link_width: None,
            },
            PciDevice {
                slot: "00:14.0".into(),
                vendor_id: 0x8086,
                device_id: 0x51ed,
                class_id: 0x0c0330,
                class_name: "USB controller (xHCI)".into(),
                description: "USB controller (xHCI): Intel".into(),
                link_speed: None,
                link_width: None,
            },
        ];

        let report = collect_from(root.path(), &pci, false).expect("audio collect succeeds");
        assert_eq!(report.pci_devices.len(), 1);
        assert_eq!(report.pci_devices[0].slot, "00:1f.3");
        assert_eq!(report.alsa_cards.len(), 1);
        assert!(report.alsa_cards[0].contains("HDA Intel PCH"));
        assert!(report
            .alsa_version
            .as_deref()
            .is_some_and(|v| v.contains("k6.8.0")));
    }
}
