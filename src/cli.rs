use clap::{Parser, Subcommand};

/// Pure-Rust Linux hardware, security & diagnostics inspector (`v0.4.0`).
#[derive(Debug, Parser)]
#[command(name = "syslens", version, about)]
pub struct Cli {
    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    pub json: bool,

    /// Exit with non-zero status if `doctor` / `audit` reports critical findings.
    #[arg(long, global = true)]
    pub strict: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Supported inspection and audit commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Quick system summary.
    Minimal,
    /// Full system report.
    Full,
    /// Operating system release and user environment.
    Os,
    /// Kernel version, cmdline, modules, and uptime.
    Kernel,
    /// Machine, motherboard, and BIOS/UEFI DMI metadata.
    #[command(visible_alias = "machine")]
    Dmi,
    /// Hypervisor and container virtualization detection.
    #[command(visible_alias = "virtualization")]
    Virt,
    /// CPU topology, frequencies, flags, load, and usage.
    Cpu,
    /// RAM and swap utilization.
    Memory,
    /// Graphics adapters and DRM VRAM metadata.
    Gpu,
    /// Display connectors, EDID, and backlight levels.
    Displays,
    /// Audio controllers and ALSA/sound server summary.
    Audio,
    /// Block devices and mounted filesystems.
    Storage,
    /// Network interfaces, traffic, and default gateway.
    Network,
    /// Listening TCP/UDP ports from /proc/net/*.
    Ports,
    /// Battery and AC adapter telemetry.
    #[command(visible_alias = "power")]
    Battery,
    /// Thermal zones and hwmon temperatures.
    Temps,
    /// Hardware fan speeds.
    Fans,
    /// Connected USB devices.
    Usb,
    /// Connected PCI devices.
    Pci,
    /// Process counts and top resource consumers.
    Processes,
    /// Unprivileged host security posture.
    Security,
    /// Run health and security diagnostics (`audit` alias).
    #[command(visible_alias = "audit")]
    Doctor,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parses_default_and_subcommands() {
        let cli = Cli::try_parse_from(["syslens"]).expect("default parses");
        assert!(!cli.json);
        assert!(!cli.strict);
        assert_eq!(cli.command, None);

        let cli_audit =
            Cli::try_parse_from(["syslens", "audit", "--json", "--strict"]).expect("audit flags");
        assert!(cli_audit.json);
        assert!(cli_audit.strict);
        assert_eq!(cli_audit.command, Some(Command::Doctor));

        let cli_ports = Cli::try_parse_from(["syslens", "ports"]).expect("ports subcommand");
        assert_eq!(cli_ports.command, Some(Command::Ports));
    }
}
