use clap::{Parser, Subcommand};

/// Pure-Rust Linux hardware, security & diagnostics inspector (`v0.3.0`).
#[derive(Debug, Parser)]
#[command(name = "syslens", version, about)]
pub struct Cli {
    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Supported inspection sections.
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parses_default_and_subcommands() {
        let cli = Cli::try_parse_from(["syslens"]).expect("default parses");
        assert!(!cli.json);
        assert_eq!(cli.command, None);

        let cli_json = Cli::try_parse_from(["syslens", "--json", "storage"]).expect("storage json");
        assert!(cli_json.json);
        assert_eq!(cli_json.command, Some(Command::Storage));

        let cli_power = Cli::try_parse_from(["syslens", "power"]).expect("power alias");
        assert_eq!(cli_power.command, Some(Command::Battery));

        let cli_net = Cli::try_parse_from(["syslens", "network", "--json"]).expect("network json");
        assert!(cli_net.json);
        assert_eq!(cli_net.command, Some(Command::Network));
    }
}
