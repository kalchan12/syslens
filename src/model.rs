use serde::{Deserialize, Serialize};

/// Strongly-typed root report produced by `syslens` collectors.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SystemReport {
    pub os: OsReport,
    pub kernel: KernelReport,
    pub dmi: DmiReport,
    pub virtualization: VirtualizationReport,
    pub cpu: CpuReport,
    pub memory: MemoryReport,
    pub gpu: Vec<GpuInfo>,
    pub displays: DisplaysReport,
    pub audio: AudioReport,
    pub storage: StorageReport,
    pub network: NetworkReport,
    pub ports: Vec<ListeningPort>,
    pub power: PowerReport,
    pub temps: TempsReport,
    pub fans: Vec<FanSensor>,
    pub usb: Vec<UsbDevice>,
    pub pci: Vec<PciDevice>,
    pub processes: ProcessSummary,
    pub security: SecurityReport,
}

/// Operating system identification and runtime environment.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OsReport {
    pub id: Option<String>,
    pub id_like: Option<String>,
    pub pretty_name: Option<String>,
    pub version_id: Option<String>,
    pub codename: Option<String>,
    pub home_url: Option<String>,
    pub hostname: String,
    pub arch: String,
    pub user: Option<String>,
    pub shell: Option<String>,
    pub desktop: Option<String>,
    pub term: Option<String>,
}

/// Kernel release, command line, loaded module count, and uptime.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct KernelReport {
    pub name: String,
    pub release: String,
    pub version: String,
    pub machine: String,
    pub cmdline: Option<String>,
    pub loaded_modules: usize,
    pub uptime_seconds: u64,
    pub uptime_display: String,
    pub boot_time_epoch: Option<u64>,
}

/// Hardware identity, motherboard, and BIOS/UEFI firmware metadata from sysfs DMI.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DmiReport {
    pub product_name: Option<String>,
    pub sys_vendor: Option<String>,
    pub product_family: Option<String>,
    pub product_uuid: Option<String>,
    pub dt_model: Option<String>,
    pub board_vendor: Option<String>,
    pub board_name: Option<String>,
    pub board_version: Option<String>,
    pub board_serial: Option<String>,
    pub board_asset_tag: Option<String>,
    pub bios_vendor: Option<String>,
    pub bios_version: Option<String>,
    pub bios_date: Option<String>,
    pub bios_release: Option<String>,
    pub ec_firmware: Option<String>,
    pub boot_mode: String,
}

/// Hypervisor and container environment detection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VirtualizationReport {
    pub virt_type: String,
    pub is_vm: bool,
    pub container: Option<String>,
}

/// CPU telemetry, topology, frequencies, flags, and load averages.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuReport {
    pub model: Option<String>,
    pub vendor: Option<String>,
    pub logical_cores: usize,
    pub physical_cores: usize,
    pub cache_size: Option<String>,
    pub mhz: Option<u64>,
    #[serde(default)]
    pub min_mhz: Option<u64>,
    #[serde(default)]
    pub max_mhz: Option<u64>,
    #[serde(default)]
    pub governor: Option<String>,
    #[serde(default)]
    pub scaling_driver: Option<String>,
    pub per_core_mhz: Vec<u64>,
    pub flags: Vec<String>,
    pub load_avg_1m: f64,
    pub load_avg_5m: f64,
    pub load_avg_15m: f64,
    pub usage_percent: Option<u8>,
}

/// System RAM and swap usage parsed from `/proc/meminfo`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryReport {
    pub total_kb: u64,
    pub free_kb: u64,
    pub available_kb: u64,
    pub buffers_kb: u64,
    pub cached_kb: u64,
    pub shared_kb: u64,
    pub used_kb: u64,
    pub swap_total_kb: u64,
    pub swap_free_kb: u64,
    pub swap_used_kb: u64,
    pub use_percent: u8,
    pub swap_use_percent: u8,
    pub human: String,
}

/// Graphics adapter metadata from PCI + `/sys/class/drm`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GpuInfo {
    pub slot: Option<String>,
    pub card: Option<String>,
    pub description: String,
    pub vendor_id: Option<String>,
    pub device_id: Option<String>,
    pub driver: Option<String>,
    pub vram_mb: Option<u64>,
    pub link_speed: Option<String>,
    pub link_width: Option<String>,
}

/// Display connectors and backlight state.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DisplaysReport {
    pub connectors: Vec<DisplayConnector>,
    pub backlights: Vec<BacklightInfo>,
}

/// Connected or discovered DRM display output.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DisplayConnector {
    pub name: String,
    pub status: String,
    pub enabled: Option<String>,
    pub resolution: Option<String>,
    pub edid_present: bool,
    pub monitor_name: Option<String>,
}

/// Backlight brightness control under `/sys/class/backlight`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BacklightInfo {
    pub name: String,
    pub brightness: u64,
    pub max_brightness: u64,
    pub percent: u8,
}

/// Audio adapters and sound server summary.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioReport {
    pub pci_devices: Vec<AudioPciDevice>,
    pub alsa_cards: Vec<String>,
    pub alsa_version: Option<String>,
    pub pulse_sinks: Option<usize>,
    pub pipewire_nodes: Option<usize>,
}

/// PCI audio controller summary.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioPciDevice {
    pub slot: String,
    pub description: String,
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
    #[serde(default)]
    pub media_type: Option<String>,
    #[serde(default)]
    pub removable: bool,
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
    #[serde(default)]
    pub inodes_total: u64,
    #[serde(default)]
    pub inodes_used: u64,
    #[serde(default)]
    pub inodes_use_percent: u8,
}

/// Network interfaces, traffic counters, and default gateway.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NetworkReport {
    pub interfaces: Vec<NetworkInterface>,
    pub default_gateway: Option<String>,
    pub default_interface: Option<String>,
    #[serde(default)]
    pub dns_servers: Vec<String>,
}

/// Network interface state from `/sys/class/net` and `/proc/net/dev`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub if_type: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub mtu: Option<u32>,
    pub mac_address: Option<String>,
    pub operstate: String,
    pub speed_mbps: Option<u32>,
    pub duplex: Option<String>,
    #[serde(default)]
    pub ipv4_addrs: Vec<String>,
    #[serde(default)]
    pub ipv6_addrs: Vec<String>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

/// Battery and AC power supply telemetry from `/sys/class/power_supply`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerReport {
    pub batteries: Vec<BatteryInfo>,
    pub ac_adapters: Vec<AcAdapterInfo>,
}

/// Battery status and energy metrics.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub name: String,
    pub status: String,
    pub capacity_percent: Option<u8>,
    pub energy_full_uwh: Option<u64>,
    pub energy_now_uwh: Option<u64>,
    pub charge_full_uah: Option<u64>,
    pub charge_now_uah: Option<u64>,
    pub voltage_uv: Option<u64>,
    pub watt_hours_design: Option<f64>,
    pub watt_hours_now: Option<f64>,
    pub watts_now: Option<f64>,
    pub technology: Option<String>,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub health_percent: Option<u8>,
    #[serde(default)]
    pub cycle_count: Option<u64>,
}

/// Mains/AC adapter online status.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AcAdapterInfo {
    pub name: String,
    pub online: bool,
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
    pub speed_mbps: Option<String>,
    #[serde(default)]
    pub usb_version: Option<String>,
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
    #[serde(default)]
    pub driver: Option<String>,
    pub link_speed: Option<String>,
    pub link_width: Option<String>,
}

/// Process state totals and top resource consumers from `/proc`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessSummary {
    pub total: usize,
    pub running: u32,
    pub sleeping: u32,
    #[serde(default)]
    pub idle: u32,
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

/// Transport protocol for a listening socket.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortProtocol {
    #[default]
    Tcp,
    Tcp6,
    Udp,
    Udp6,
}

/// Local bind scope for a listening socket.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PortExposure {
    #[default]
    Loopback,
    Wildcard,
    Address,
}

/// Listening TCP/UDP socket parsed natively from `/proc/net/*`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListeningPort {
    pub protocol: PortProtocol,
    pub local_addr: String,
    pub port: u16,
    pub exposure: PortExposure,
    pub uid: u32,
    pub inode: u64,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub service: Option<String>,
}

/// Readable OpenSSH daemon posture summary.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshPosture {
    pub config_readable: bool,
    pub port: Option<u16>,
    pub permit_root_login: Option<String>,
    pub password_authentication: Option<String>,
    pub pubkey_authentication: Option<String>,
}

/// Firewall presence and unprivileged state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirewallStatus {
    pub backend: Option<String>,
    pub state: String,
}

/// CPU speculative-execution / hardware vulnerability status from sysfs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuVulnerability {
    pub name: String,
    pub status: String,
    pub mitigated: bool,
}

/// Host security and hardening posture collected without root privileges.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityReport {
    pub aslr_level: Option<u8>,
    pub aslr: String,
    pub ptrace_scope: Option<u8>,
    #[serde(default)]
    pub kptr_restrict: Option<u8>,
    #[serde(default)]
    pub dmesg_restrict: Option<u8>,
    #[serde(default)]
    pub unprivileged_bpf_disabled: Option<u8>,
    #[serde(default)]
    pub protected_symlinks: Option<u8>,
    #[serde(default)]
    pub protected_hardlinks: Option<u8>,
    pub apparmor_enabled: bool,
    pub apparmor_profiles: Option<usize>,
    pub selinux: String,
    #[serde(default)]
    pub lsm_stack: Option<String>,
    #[serde(default)]
    pub lockdown: Option<String>,
    pub secure_boot: String,
    pub reboot_required: bool,
    pub failed_systemd_units: Option<Vec<String>>,
    pub ssh: SshPosture,
    pub firewall: FirewallStatus,
    #[serde(default)]
    pub cpu_vulnerabilities: Vec<CpuVulnerability>,
}

/// Severity level for `doctor` / `audit` findings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    #[default]
    Ok,
    Warn,
    Critical,
}

/// Individual health or security audit finding.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    pub check: String,
    pub severity: Severity,
    pub message: String,
    pub remediation: Option<String>,
}

/// Unified `syslens doctor` / `syslens audit` report.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditReport {
    pub findings: Vec<AuditFinding>,
    pub ok_count: usize,
    pub warn_count: usize,
    pub critical_count: usize,
}
