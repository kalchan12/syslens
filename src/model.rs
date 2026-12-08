use serde::{Deserialize, Serialize};

/// Strongly-typed root report produced by `syslens` collectors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SystemReport {
    pub cpu: CpuReport,
    pub storage: StorageReport,
    pub temps: TempsReport,
    pub fans: Vec<FanSensor>,
    pub usb: Vec<UsbDevice>,
    pub pci: Vec<PciDevice>,
    pub processes: ProcessSummary,
}

/// CPU telemetry collected in Phase 1 (usage sampling).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuReport {
    pub usage_percent: Option<u8>,
}

/// Physical block devices and mounted filesystems.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StorageReport {
    pub disks: Vec<DiskInfo>,
    pub filesystems: Vec<FilesystemInfo>,
}

/// Physical storage device from `/sys/block`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub size_bytes: u64,
    pub size_human: String,
    pub model: Option<String>,
    pub partitions: Vec<PartitionInfo>,
}

/// Disk partition discovered under `/sys/block/<disk>`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartitionInfo {
    pub name: String,
    pub size_bytes: u64,
    pub size_human: String,
    pub mount: Option<String>,
}

/// Mounted filesystem capacity and usage statistics from `statvfs`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FilesystemInfo {
    pub device: String,
    pub mount_point: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub avail_bytes: u64,
    pub total_human: String,
    pub used_human: String,
    pub avail_human: String,
    pub use_percent: u8,
}

/// Thermal zone and hwmon temperature readings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TempsReport {
    pub zones: Vec<ThermalZone>,
    pub hwmon: Vec<HwmonTemp>,
}

/// Kernel thermal zone reading from `/sys/class/thermal/thermal_zone*`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ThermalZone {
    pub name: String,
    pub celsius: f64,
}

/// Hardware monitoring temperature sensor from `/sys/class/hwmon/hwmon*`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HwmonTemp {
    pub chip: String,
    pub sensor: String,
    pub label: Option<String>,
    pub celsius: f64,
}

/// Fan speed reading from `/sys/class/hwmon/hwmon*`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FanSensor {
    pub chip: String,
    pub sensor: String,
    pub name: String,
    pub rpm: u32,
}

/// USB device discovered under `/sys/bus/usb/devices`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsbDevice {
    pub bus: String,
    pub device: String,
    pub vendor_id: String,
    pub product_id: String,
    pub description: String,
}

/// PCI device discovered under `/sys/bus/pci/devices`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PciDevice {
    pub slot: String,
    pub vendor_id: u16,
    pub device_id: u16,
    pub class_id: u32,
    pub class_name: String,
    pub description: String,
}

/// Process state totals and top resource consumers from `/proc`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessSummary {
    pub total: usize,
    pub running: u32,
    pub sleeping: u32,
    pub zombie: u32,
    pub stopped: u32,
    pub top_cpu: Vec<TopCpuProcess>,
    pub top_mem: Vec<TopMemProcess>,
}

/// Process ranked by approximate CPU utilization.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TopCpuProcess {
    pub pid: u32,
    pub cpu_percent: f64,
    pub mem_percent: f64,
    pub command: String,
}

/// Process ranked by resident set size (`VmRSS` in KiB).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TopMemProcess {
    pub pid: u32,
    pub rss_kb: u64,
    pub command: String,
}
