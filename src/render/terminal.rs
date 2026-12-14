use std::fmt::Write;
use std::io::IsTerminal;

use crate::model::{
    AudioReport, AuditReport, CpuReport, DisplaysReport, DmiReport, FanSensor, GpuInfo,
    KernelReport, ListeningPort, MemoryReport, NetworkReport, OsReport, PciDevice, PowerReport,
    ProcessSummary, SecurityReport, Severity, StorageReport, SystemReport, TempsReport, UsbDevice,
    VirtualizationReport,
};
use crate::snapshot::{DiffKind, SnapshotDiff, SnapshotMeta};
use crate::sysfs::format_bytes_short;

/// ANSI color palette controlled by TTY detection, `NO_COLOR`, and `--no-color`.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub color: bool,
}

impl Theme {
    pub fn detect(no_color_flag: bool) -> Self {
        let env_no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        let is_tty = std::io::stdout().is_terminal();
        Self {
            color: is_tty && !no_color_flag && !env_no_color,
        }
    }

    pub const fn plain() -> Self {
        Self { color: false }
    }

    fn bold(&self) -> &'static str {
        if self.color {
            "\x1b[1m"
        } else {
            ""
        }
    }
    fn dim(&self) -> &'static str {
        if self.color {
            "\x1b[2;37m"
        } else {
            ""
        }
    }
    fn cyan(&self) -> &'static str {
        if self.color {
            "\x1b[1;36m"
        } else {
            ""
        }
    }
    fn green(&self) -> &'static str {
        if self.color {
            "\x1b[1;32m"
        } else {
            ""
        }
    }
    fn yellow(&self) -> &'static str {
        if self.color {
            "\x1b[1;33m"
        } else {
            ""
        }
    }
    fn red(&self) -> &'static str {
        if self.color {
            "\x1b[1;31m"
        } else {
            ""
        }
    }
    fn reset(&self) -> &'static str {
        if self.color {
            "\x1b[0m"
        } else {
            ""
        }
    }

    fn pct_color(&self, pct: u8) -> &'static str {
        if pct >= 85 {
            self.red()
        } else if pct >= 65 {
            self.yellow()
        } else {
            self.green()
        }
    }

    fn temp_color(&self, celsius: f64) -> &'static str {
        if celsius >= 80.0 {
            self.red()
        } else if celsius >= 60.0 {
            self.yellow()
        } else {
            self.green()
        }
    }
}

/// Render a proportional Unicode usage bar (e.g., `[████████░░░░] 67%`).
pub fn usage_bar(percent: u8, width: usize, theme: Theme) -> String {
    let pct = percent.min(100);
    let filled = (usize::from(pct) * width) / 100;
    let empty = width.saturating_sub(filled);
    let color = theme.pct_color(pct);
    format!(
        "{color}{}{}{} {pct}%{}",
        "█".repeat(filled),
        theme.dim(),
        "░".repeat(empty),
        theme.reset()
    )
}

fn box_start(out: &mut String, title: &str, theme: Theme) {
    let width = 66usize;
    let title_len = title.chars().count();
    let dashes = width.saturating_sub(title_len + 5);
    let _ = writeln!(
        out,
        "{}╭─ {}{} {}{}╮{}",
        theme.dim(),
        theme.cyan(),
        title,
        theme.dim(),
        "─".repeat(dashes),
        theme.reset()
    );
}

fn box_end(out: &mut String, theme: Theme) {
    let _ = writeln!(out, "{}╰{}╯{}", theme.dim(), "─".repeat(66), theme.reset());
}

fn kv(out: &mut String, key: &str, val: &str, theme: Theme) {
    let _ = writeln!(out, "{}│{} {:<18} {}", theme.dim(), theme.reset(), key, val);
}

fn kv_opt(out: &mut String, key: &str, val: Option<&str>, theme: Theme) {
    if let Some(v) = val.filter(|s| !s.is_empty()) {
        kv(out, key, v, theme);
    }
}

fn line(out: &mut String, text: &str, theme: Theme) {
    let _ = writeln!(out, "{}│{} {text}", theme.dim(), theme.reset());
}

/// Render a concise single-screen system overview.
pub fn render_minimal(report: &SystemReport, theme: Theme) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}syslens{} {}v{}{}",
        theme.cyan(),
        theme.reset(),
        theme.dim(),
        env!("CARGO_PKG_VERSION"),
        theme.reset()
    );
    box_start(&mut out, "System Overview", theme);
    kv(
        &mut out,
        "Host",
        &format!(
            "{} ({})",
            report.os.hostname,
            report.os.pretty_name.as_deref().unwrap_or("Linux")
        ),
        theme,
    );
    kv(
        &mut out,
        "Kernel",
        &format!("{} ({})", report.kernel.release, report.kernel.machine),
        theme,
    );
    kv(&mut out, "Uptime", &report.kernel.uptime_display, theme);
    if let Some(model) = &report.cpu.model {
        kv(
            &mut out,
            "CPU",
            &format!(
                "{model} ({}C/{}T)",
                report.cpu.physical_cores, report.cpu.logical_cores
            ),
            theme,
        );
    }
    if let Some(pct) = report.cpu.usage_percent {
        kv(&mut out, "CPU Usage", &usage_bar(pct, 24, theme), theme);
    }
    if report.memory.total_kb > 0 {
        kv(
            &mut out,
            "Memory",
            &format!(
                "{}  {}",
                report.memory.human,
                usage_bar(report.memory.use_percent, 18, theme)
            ),
            theme,
        );
    }
    if let Some(root_fs) = report
        .storage
        .filesystems
        .iter()
        .find(|f| f.mount_point == "/")
        .or_else(|| report.storage.filesystems.first())
    {
        kv(
            &mut out,
            "Root Disk",
            &format!(
                "{} ({}/{}) {}",
                root_fs.mount_point,
                root_fs.used_human,
                root_fs.total_human,
                usage_bar(root_fs.use_percent, 16, theme)
            ),
            theme,
        );
    }
    if let Some(gw) = &report.network.default_gateway {
        kv(
            &mut out,
            "Gateway",
            &format!(
                "{gw} via {}",
                report.network.default_interface.as_deref().unwrap_or("?")
            ),
            theme,
        );
    }
    kv(
        &mut out,
        "Listening Ports",
        &report.ports.len().to_string(),
        theme,
    );
    box_end(&mut out, theme);
    out
}

pub fn render_os(os: &OsReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Operating System", theme);
    kv_opt(&mut out, "Distribution", os.pretty_name.as_deref(), theme);
    kv_opt(&mut out, "ID", os.id.as_deref(), theme);
    kv_opt(&mut out, "Version", os.version_id.as_deref(), theme);
    kv_opt(&mut out, "Codename", os.codename.as_deref(), theme);
    kv(&mut out, "Hostname", &os.hostname, theme);
    kv(&mut out, "Arch", &os.arch, theme);
    kv_opt(&mut out, "User", os.user.as_deref(), theme);
    kv_opt(&mut out, "Shell", os.shell.as_deref(), theme);
    kv_opt(&mut out, "Desktop", os.desktop.as_deref(), theme);
    box_end(&mut out, theme);
    out
}

pub fn render_kernel(kernel: &KernelReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Kernel & Uptime", theme);
    kv(
        &mut out,
        "Kernel",
        &format!("{} {} ({})", kernel.name, kernel.release, kernel.machine),
        theme,
    );
    kv(&mut out, "Uptime", &kernel.uptime_display, theme);
    kv(
        &mut out,
        "Loaded Modules",
        &kernel.loaded_modules.to_string(),
        theme,
    );
    kv_opt(&mut out, "Cmdline", kernel.cmdline.as_deref(), theme);
    box_end(&mut out, theme);
    out
}

pub fn render_dmi(dmi: &DmiReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Hardware & Firmware (DMI)", theme);
    kv_opt(&mut out, "Vendor", dmi.sys_vendor.as_deref(), theme);
    kv_opt(&mut out, "Product", dmi.product_name.as_deref(), theme);
    kv_opt(&mut out, "Family", dmi.product_family.as_deref(), theme);
    kv_opt(&mut out, "Board", dmi.board_name.as_deref(), theme);
    kv_opt(&mut out, "Board Vendor", dmi.board_vendor.as_deref(), theme);
    kv_opt(
        &mut out,
        "Board Version",
        dmi.board_version.as_deref(),
        theme,
    );
    kv_opt(&mut out, "BIOS Vendor", dmi.bios_vendor.as_deref(), theme);
    kv_opt(&mut out, "BIOS Version", dmi.bios_version.as_deref(), theme);
    kv_opt(&mut out, "BIOS Date", dmi.bios_date.as_deref(), theme);
    kv_opt(&mut out, "BIOS Release", dmi.bios_release.as_deref(), theme);
    kv_opt(&mut out, "EC Firmware", dmi.ec_firmware.as_deref(), theme);
    kv(&mut out, "Boot Mode", &dmi.boot_mode, theme);
    kv_opt(&mut out, "Device Tree", dmi.dt_model.as_deref(), theme);
    box_end(&mut out, theme);
    out
}

pub fn render_virt(virt: &VirtualizationReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Virtualization", theme);
    kv(&mut out, "Type", &virt.virt_type, theme);
    kv(
        &mut out,
        "Virtualized",
        if virt.is_vm { "yes" } else { "no" },
        theme,
    );
    kv_opt(&mut out, "Container", virt.container.as_deref(), theme);
    box_end(&mut out, theme);
    out
}

pub fn render_cpu(cpu: &CpuReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "CPU", theme);
    kv_opt(&mut out, "Model", cpu.model.as_deref(), theme);
    kv_opt(&mut out, "Vendor", cpu.vendor.as_deref(), theme);
    kv(
        &mut out,
        "Cores",
        &format!(
            "{} physical / {} logical",
            cpu.physical_cores, cpu.logical_cores
        ),
        theme,
    );
    if let Some(mhz) = cpu.mhz {
        kv(&mut out, "Frequency", &format!("{mhz} MHz"), theme);
    }
    if !cpu.per_core_mhz.is_empty() {
        let min = cpu.per_core_mhz.iter().copied().min().unwrap_or(0);
        let max = cpu.per_core_mhz.iter().copied().max().unwrap_or(0);
        let sum: u64 = cpu.per_core_mhz.iter().sum();
        let avg = sum / cpu.per_core_mhz.len() as u64;
        kv(
            &mut out,
            "Core Clocks",
            &format!("{min}–{max} MHz (avg {avg} MHz)"),
            theme,
        );
    }
    if let (Some(min), Some(max)) = (cpu.min_mhz, cpu.max_mhz) {
        kv(&mut out, "Clock Range", &format!("{min}–{max} MHz"), theme);
    }
    if let Some(gov) = &cpu.governor {
        let drv = cpu
            .scaling_driver
            .as_deref()
            .map_or_else(String::new, |d| format!(" ({d})"));
        kv(&mut out, "Governor", &format!("{gov}{drv}"), theme);
    }
    kv_opt(&mut out, "Cache", cpu.cache_size.as_deref(), theme);
    const KEY_FLAGS: &[&str] = &["vmx", "svm", "avx2", "avx512f", "aes", "sha_ni", "neon"];
    let notable: Vec<&str> = KEY_FLAGS
        .iter()
        .copied()
        .filter(|f| cpu.flags.iter().any(|cf| cf == f))
        .collect();
    if !notable.is_empty() {
        kv(&mut out, "Features", &notable.join(", "), theme);
    }
    if let Some(pct) = cpu.usage_percent {
        kv(&mut out, "Usage", &usage_bar(pct, 24, theme), theme);
    }
    kv(
        &mut out,
        "Load (1/5/15m)",
        &format!(
            "{:.2} / {:.2} / {:.2}",
            cpu.load_avg_1m, cpu.load_avg_5m, cpu.load_avg_15m
        ),
        theme,
    );
    box_end(&mut out, theme);
    out
}

pub fn render_memory(mem: &MemoryReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Memory", theme);
    kv(&mut out, "Summary", &mem.human, theme);
    kv(
        &mut out,
        "Usage",
        &usage_bar(mem.use_percent, 24, theme),
        theme,
    );
    kv(
        &mut out,
        "Available",
        &format!("{} MiB", mem.available_kb / 1024),
        theme,
    );
    kv(
        &mut out,
        "Buffers / Cache",
        &format!(
            "{} MiB / {} MiB",
            mem.buffers_kb / 1024,
            mem.cached_kb / 1024
        ),
        theme,
    );
    if mem.swap_total_kb > 0 {
        kv(
            &mut out,
            "Swap",
            &format!(
                "{} / {} MiB  {}",
                mem.swap_used_kb / 1024,
                mem.swap_total_kb / 1024,
                usage_bar(mem.swap_use_percent, 16, theme)
            ),
            theme,
        );
    }
    box_end(&mut out, theme);
    out
}

pub fn render_gpu(gpus: &[GpuInfo], theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "GPU", theme);
    if gpus.is_empty() {
        line(&mut out, "No GPU adapters detected", theme);
    } else {
        for g in gpus {
            line(&mut out, &g.description, theme);
            if let Some(slot) = &g.slot {
                let card = g
                    .card
                    .as_deref()
                    .map_or_else(String::new, |c| format!(" ({c})"));
                kv(&mut out, "  Slot", &format!("{slot}{card}"), theme);
            } else {
                kv_opt(&mut out, "  Device", g.card.as_deref(), theme);
            }
            if let Some(driver) = &g.driver {
                kv(&mut out, "  Driver", driver, theme);
            }
            if let Some(vram) = g.vram_mb {
                kv(&mut out, "  VRAM", &format!("{vram} MiB"), theme);
            }
            if let Some(speed) = &g.link_speed {
                let width = g
                    .link_width
                    .as_deref()
                    .map_or_else(String::new, |w| format!(" x{w}"));
                kv(&mut out, "  PCIe Link", &format!("{speed}{width}"), theme);
            }
        }
    }
    box_end(&mut out, theme);
    out
}

pub fn render_displays(displays: &DisplaysReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Displays & Backlight", theme);
    if displays.connectors.is_empty() {
        line(&mut out, "No active display connectors found", theme);
    } else {
        for c in &displays.connectors {
            let res = c.resolution.as_deref().unwrap_or("auto");
            let mon = c.monitor_name.as_deref().unwrap_or("");
            line(
                &mut out,
                &format!("{:<12} {:<11} {:<12} {mon}", c.name, c.status, res),
                theme,
            );
        }
    }
    for bl in &displays.backlights {
        kv(&mut out, &bl.name, &usage_bar(bl.percent, 20, theme), theme);
    }
    box_end(&mut out, theme);
    out
}

pub fn render_audio(audio: &AudioReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Audio", theme);
    for dev in &audio.pci_devices {
        kv(&mut out, &dev.slot, &dev.description, theme);
    }
    for card in &audio.alsa_cards {
        kv(&mut out, "ALSA Card", card, theme);
    }
    kv_opt(
        &mut out,
        "ALSA Version",
        audio.alsa_version.as_deref(),
        theme,
    );
    if let Some(sinks) = audio.pulse_sinks {
        kv(&mut out, "Pulse Sinks", &sinks.to_string(), theme);
    }
    if let Some(nodes) = audio.pipewire_nodes {
        kv(&mut out, "PipeWire Nodes", &nodes.to_string(), theme);
    }
    box_end(&mut out, theme);
    out
}

pub fn render_storage(storage: &StorageReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Storage & Filesystems", theme);
    for disk in &storage.disks {
        let media = disk
            .media_type
            .as_deref()
            .map_or_else(String::new, |m| format!(" [{m}]"));
        let rem = if disk.removable { " (removable)" } else { "" };
        kv(
            &mut out,
            &format!("/dev/{}", disk.name),
            &format!(
                "{}{media}{rem}  {}",
                disk.size_human,
                disk.model.as_deref().unwrap_or("")
            ),
            theme,
        );
        for part in &disk.partitions {
            let mnt = part.mount.as_deref().unwrap_or("-");
            line(
                &mut out,
                &format!("  └─ {:<12} {:<8} {mnt}", part.name, part.size_human),
                theme,
            );
        }
    }
    for fs in &storage.filesystems {
        let inode_note = if fs.inodes_total > 0 && fs.inodes_use_percent >= 50 {
            format!(" [inodes {}%]", fs.inodes_use_percent)
        } else {
            String::new()
        };
        kv(
            &mut out,
            &fs.mount_point,
            &format!(
                "{} ({}/{})  {}{inode_note}",
                fs.fs_type,
                fs.used_human,
                fs.total_human,
                usage_bar(fs.use_percent, 16, theme)
            ),
            theme,
        );
    }
    box_end(&mut out, theme);
    out
}

pub fn render_network(net: &NetworkReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Network", theme);
    for iface in &net.interfaces {
        let speed = iface
            .speed_mbps
            .map_or_else(|| "?".to_string(), |s| format!("{s} Mb/s"));
        let duplex = iface
            .duplex
            .as_deref()
            .map_or_else(String::new, |d| format!(" ({d})"));
        let kind = iface
            .kind
            .as_deref()
            .map_or_else(String::new, |k| format!(" [{k}]"));
        let mtu = iface
            .mtu
            .map_or_else(String::new, |m| format!(" | mtu={m}"));
        let traffic = format!(
            "rx={} tx={}",
            format_bytes_short(iface.rx_bytes),
            format_bytes_short(iface.tx_bytes)
        );
        kv(
            &mut out,
            &iface.name,
            &format!(
                "{}{kind} | mac={} | speed={speed}{duplex}{mtu} | {traffic}",
                iface.operstate,
                iface.mac_address.as_deref().unwrap_or("?"),
            ),
            theme,
        );
        if !iface.ipv4_addrs.is_empty() {
            kv(&mut out, "  IPv4", &iface.ipv4_addrs.join(", "), theme);
        }
        if !iface.ipv6_addrs.is_empty() {
            let shown: Vec<&str> = iface
                .ipv6_addrs
                .iter()
                .take(2)
                .map(String::as_str)
                .collect();
            kv(&mut out, "  IPv6", &shown.join(", "), theme);
        }
    }
    if let Some(gw) = &net.default_gateway {
        kv(
            &mut out,
            "Default Gateway",
            &format!(
                "{gw} via {}",
                net.default_interface.as_deref().unwrap_or("?")
            ),
            theme,
        );
    }
    if !net.dns_servers.is_empty() {
        kv(&mut out, "DNS Servers", &net.dns_servers.join(", "), theme);
    }
    box_end(&mut out, theme);
    out
}

pub fn render_ports(ports: &[ListeningPort], theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Listening Ports", theme);
    if ports.is_empty() {
        line(&mut out, "No listening ports found", theme);
    } else {
        for p in ports {
            let proto = format!("{:?}", p.protocol).to_lowercase();
            let scope = format!("{:?}", p.exposure).to_lowercase();
            let svc = p
                .service
                .as_deref()
                .map_or_else(String::new, |s| format!(" ({s})"));
            let owner = p.user.as_deref().map_or_else(
                || format!("uid={}", p.uid),
                |u| format!("user={u} ({})", p.uid),
            );
            line(
                &mut out,
                &format!(
                    "{:<5} {:<22} port={:<12} scope={:<9} {owner}",
                    proto,
                    p.local_addr,
                    format!("{}{svc}", p.port),
                    scope,
                ),
                theme,
            );
        }
    }
    box_end(&mut out, theme);
    out
}

pub fn render_power(power: &PowerReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Power & Battery", theme);
    if power.batteries.is_empty() && power.ac_adapters.is_empty() {
        line(&mut out, "No power supply entries found", theme);
    }
    for b in &power.batteries {
        let pct = b
            .capacity_percent
            .map_or_else(|| "?".to_string(), |c| format!("{c}%"));
        let mut details = vec![format!("{} ({pct})", b.status)];
        if let (Some(now), Some(full)) = (b.watt_hours_now, b.watt_hours_design) {
            details.push(format!("{now:.1}/{full:.1} Wh"));
        } else if let Some(full) = b.watt_hours_design {
            details.push(format!("{full:.1} Wh"));
        }
        if let Some(watts) = b.watts_now {
            details.push(format!("{watts:.1} W"));
        }
        if let Some(tech) = &b.technology {
            details.push(tech.clone());
        }
        if let Some(health) = b.health_percent {
            details.push(format!("health {health}%"));
        }
        if let Some(cycles) = b.cycle_count {
            details.push(format!("{cycles} cycles"));
        }
        if let Some(model) = &b.model {
            details.push(model.clone());
        }
        kv(&mut out, &b.name, &details.join(" | "), theme);
    }
    for ac in &power.ac_adapters {
        kv(
            &mut out,
            &ac.name,
            if ac.online { "online" } else { "offline" },
            theme,
        );
    }
    box_end(&mut out, theme);
    out
}

pub fn render_temps(temps: &TempsReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Temperatures", theme);
    for z in &temps.zones {
        let c = theme.temp_color(z.celsius);
        kv(
            &mut out,
            &z.name,
            &format!("{c}{:.1}°C{}", z.celsius, theme.reset()),
            theme,
        );
    }
    for h in &temps.hwmon {
        let c = theme.temp_color(h.celsius);
        let label = h.label.as_deref().unwrap_or(&h.sensor);
        kv(
            &mut out,
            &format!("{}/{}", h.chip, label),
            &format!("{c}{:.1}°C{}", h.celsius, theme.reset()),
            theme,
        );
    }
    box_end(&mut out, theme);
    out
}

pub fn render_fans(fans: &[FanSensor], theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Cooling Fans", theme);
    if fans.is_empty() {
        line(&mut out, "No fan sensors detected", theme);
    } else {
        for f in fans {
            kv(
                &mut out,
                &f.name,
                &format!("{} RPM ({}/{})", f.rpm, f.chip, f.sensor),
                theme,
            );
        }
    }
    box_end(&mut out, theme);
    out
}

pub fn render_usb(usb: &[UsbDevice], theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "USB Devices", theme);
    for u in usb {
        let spd = u
            .speed_mbps
            .as_deref()
            .map_or_else(String::new, |s| format!(" ({s} Mbps)"));
        let ver = u
            .usb_version
            .as_deref()
            .map_or_else(String::new, |v| format!(" [USB {v}]"));
        line(
            &mut out,
            &format!(
                "Bus {} Dev {}  {}:{}  {}{spd}{ver}",
                u.bus, u.device, u.vendor_id, u.product_id, u.description
            ),
            theme,
        );
    }
    box_end(&mut out, theme);
    out
}

pub fn render_pci(pci: &[PciDevice], theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "PCI Devices", theme);
    for p in pci {
        let drv = p
            .driver
            .as_deref()
            .map_or_else(String::new, |d| format!(" ({d})"));
        let link = match (&p.link_speed, &p.link_width) {
            (Some(s), Some(w)) => format!(" [{s} x{w}]"),
            (Some(s), None) => format!(" [{s}]"),
            _ => String::new(),
        };
        line(
            &mut out,
            &format!("{}  {}{drv}{link}", p.slot, p.description),
            theme,
        );
    }
    box_end(&mut out, theme);
    out
}

pub fn render_processes(procs: &ProcessSummary, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Processes", theme);
    kv(
        &mut out,
        "Totals",
        &format!(
            "{} total ({} running, {} sleeping, {} idle, {} zombie, {} stopped)",
            procs.total, procs.running, procs.sleeping, procs.idle, procs.zombie, procs.stopped
        ),
        theme,
    );
    if !procs.top_cpu.is_empty() {
        line(
            &mut out,
            &format!("{}Top CPU:{}", theme.bold(), theme.reset()),
            theme,
        );
        for p in &procs.top_cpu {
            line(
                &mut out,
                &format!(
                    "  PID {:>6}  CPU {:>5.1}%  MEM {:>5.1}%  {}",
                    p.pid, p.cpu_percent, p.mem_percent, p.command
                ),
                theme,
            );
        }
    }
    if !procs.top_mem.is_empty() {
        line(
            &mut out,
            &format!("{}Top Memory (RSS):{}", theme.bold(), theme.reset()),
            theme,
        );
        for p in &procs.top_mem {
            line(
                &mut out,
                &format!(
                    "  PID {:>6}  RSS {:>8}  {}",
                    p.pid,
                    format_bytes_short(p.rss_kb.saturating_mul(1024)),
                    p.command
                ),
                theme,
            );
        }
    }
    box_end(&mut out, theme);
    out
}

pub fn render_security(sec: &SecurityReport, theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Security Posture", theme);
    kv(&mut out, "ASLR", &sec.aslr, theme);
    if let Some(yama) = sec.ptrace_scope {
        kv(&mut out, "Yama ptrace", &yama.to_string(), theme);
    }
    kv(
        &mut out,
        "AppArmor",
        if sec.apparmor_enabled {
            "enabled"
        } else {
            "disabled"
        },
        theme,
    );
    kv(&mut out, "SELinux", &sec.selinux, theme);
    kv_opt(&mut out, "LSM Stack", sec.lsm_stack.as_deref(), theme);
    kv_opt(&mut out, "Lockdown", sec.lockdown.as_deref(), theme);
    kv(&mut out, "Secure Boot", &sec.secure_boot, theme);
    kv(
        &mut out,
        "Firewall",
        &format!(
            "{} ({})",
            sec.firewall.state,
            sec.firewall.backend.as_deref().unwrap_or("none")
        ),
        theme,
    );
    let mut sysctls = Vec::new();
    if let Some(v) = sec.kptr_restrict {
        sysctls.push(format!("kptr={v}"));
    }
    if let Some(v) = sec.dmesg_restrict {
        sysctls.push(format!("dmesg={v}"));
    }
    if let Some(v) = sec.unprivileged_bpf_disabled {
        sysctls.push(format!("bpf_dis={v}"));
    }
    if let Some(v) = sec.protected_symlinks {
        sysctls.push(format!("sym={v}"));
    }
    if let Some(v) = sec.protected_hardlinks {
        sysctls.push(format!("hard={v}"));
    }
    if !sysctls.is_empty() {
        kv(&mut out, "Kernel Sysctls", &sysctls.join(" "), theme);
    }
    if sec.ssh.config_readable {
        let root_login = sec.ssh.permit_root_login.as_deref().unwrap_or("default");
        let pass_auth = sec
            .ssh
            .password_authentication
            .as_deref()
            .unwrap_or("default");
        kv(
            &mut out,
            "SSH Posture",
            &format!("PermitRootLogin={root_login}, PasswordAuth={pass_auth}"),
            theme,
        );
    }
    if !sec.cpu_vulnerabilities.is_empty() {
        let total = sec.cpu_vulnerabilities.len();
        let mitigated = sec
            .cpu_vulnerabilities
            .iter()
            .filter(|v| v.mitigated)
            .count();
        let unmitigated: Vec<&str> = sec
            .cpu_vulnerabilities
            .iter()
            .filter(|v| !v.mitigated)
            .map(|v| v.name.as_str())
            .collect();
        let summary = if unmitigated.is_empty() {
            format!("{mitigated}/{total} mitigated or not affected")
        } else {
            format!(
                "{mitigated}/{total} mitigated (vulnerable: {})",
                unmitigated.join(", ")
            )
        };
        kv(&mut out, "CPU Mitigations", &summary, theme);
    }
    kv(
        &mut out,
        "Reboot Required",
        if sec.reboot_required { "yes" } else { "no" },
        theme,
    );
    box_end(&mut out, theme);
    out
}

/// Render all sections of a full [`SystemReport`].
pub fn render_full(report: &SystemReport, theme: Theme) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}syslens{} {}v{} — Full Report{}",
        theme.cyan(),
        theme.reset(),
        theme.dim(),
        env!("CARGO_PKG_VERSION"),
        theme.reset()
    );
    out.push_str(&render_os(&report.os, theme));
    out.push_str(&render_kernel(&report.kernel, theme));
    out.push_str(&render_dmi(&report.dmi, theme));
    out.push_str(&render_virt(&report.virtualization, theme));
    out.push_str(&render_cpu(&report.cpu, theme));
    out.push_str(&render_memory(&report.memory, theme));
    out.push_str(&render_gpu(&report.gpu, theme));
    out.push_str(&render_displays(&report.displays, theme));
    out.push_str(&render_audio(&report.audio, theme));
    out.push_str(&render_storage(&report.storage, theme));
    out.push_str(&render_network(&report.network, theme));
    out.push_str(&render_ports(&report.ports, theme));
    out.push_str(&render_power(&report.power, theme));
    out.push_str(&render_temps(&report.temps, theme));
    out.push_str(&render_fans(&report.fans, theme));
    out.push_str(&render_usb(&report.usb, theme));
    out.push_str(&render_pci(&report.pci, theme));
    out.push_str(&render_processes(&report.processes, theme));
    out.push_str(&render_security(&report.security, theme));
    out
}

/// Render health & security audit findings.
pub fn render_audit(audit: &AuditReport, theme: Theme) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "{}syslens Health & Security Audit{} {}v{}{}",
        theme.bold(),
        theme.reset(),
        theme.dim(),
        env!("CARGO_PKG_VERSION"),
        theme.reset()
    );
    let _ = writeln!(out, "{}{}{}", theme.dim(), "─".repeat(66), theme.reset());
    for f in &audit.findings {
        let (color, icon) = match f.severity {
            Severity::Ok => (theme.green(), "✓"),
            Severity::Warn => (theme.yellow(), "⚠"),
            Severity::Critical => (theme.red(), "✗"),
        };
        let _ = writeln!(
            out,
            "{color}{icon}{} [{}] {}",
            theme.reset(),
            f.check,
            f.message
        );
        if let Some(rem) = &f.remediation {
            let _ = writeln!(out, "    {}-> {rem}{}", theme.dim(), theme.reset());
        }
    }
    let _ = writeln!(out, "{}{}{}", theme.dim(), "─".repeat(66), theme.reset());
    let _ = writeln!(
        out,
        "Summary: {} ok, {} warning(s), {} critical",
        audit.ok_count, audit.warn_count, audit.critical_count
    );
    out
}

/// Render saved snapshot listing.
pub fn render_snapshot_list(items: &[SnapshotMeta], theme: Theme) -> String {
    let mut out = String::new();
    box_start(&mut out, "Saved Snapshots", theme);
    if items.is_empty() {
        line(&mut out, "No snapshots found.", theme);
    } else {
        for item in items {
            line(
                &mut out,
                &format!("{:<40} {} bytes", item.name, item.size_bytes),
                theme,
            );
        }
    }
    box_end(&mut out, theme);
    out
}

/// Render semantic snapshot diff output.
pub fn render_snapshot_diff(diff: &SnapshotDiff, theme: Theme) -> String {
    let mut out = String::new();
    let target = diff.target.as_deref().unwrap_or("current");
    let _ = writeln!(
        out,
        "{}Comparing snapshot:{} {} -> {}",
        theme.bold(),
        theme.reset(),
        diff.baseline,
        target
    );
    if diff.entries.is_empty() {
        let _ = writeln!(
            out,
            "{}✓{} No changes detected.",
            theme.green(),
            theme.reset()
        );
        return out;
    }

    for entry in &diff.entries {
        match entry.kind {
            DiffKind::Added => {
                let _ = writeln!(
                    out,
                    "  {}ADDED{}    {}: {}",
                    theme.green(),
                    theme.reset(),
                    entry.path,
                    entry.new_value.as_deref().unwrap_or("")
                );
            }
            DiffKind::Removed => {
                let _ = writeln!(
                    out,
                    "  {}REMOVED{}  {}: {}",
                    theme.red(),
                    theme.reset(),
                    entry.path,
                    entry.old_value.as_deref().unwrap_or("")
                );
            }
            DiffKind::Changed => {
                let _ = writeln!(
                    out,
                    "  {}CHANGED{}  {}: {} -> {}",
                    theme.yellow(),
                    theme.reset(),
                    entry.path,
                    entry.old_value.as_deref().unwrap_or(""),
                    entry.new_value.as_deref().unwrap_or("")
                );
            }
        }
    }
    let _ = writeln!(
        out,
        "\nSummary: {} changed, {} added, {} removed",
        diff.changed_count, diff.added_count, diff.removed_count
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plain_theme_has_no_ansi_escapes() {
        let report = SystemReport::default();
        let rendered = render_minimal(&report, Theme::plain());
        assert!(!rendered.contains('\x1b'));
        assert!(rendered.contains("System Overview"));
        assert!(rendered.contains("╭─"));
        assert!(rendered.contains("╰"));
    }

    #[test]
    fn test_usage_bar_plain() {
        let bar = usage_bar(50, 10, Theme::plain());
        assert_eq!(bar, "█████░░░░░ 50%");
    }
}
