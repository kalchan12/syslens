use clap::{Parser, Subcommand};

/// Pure-Rust Linux hardware, security & diagnostics inspector (`v0.2.0`).
#[derive(Debug, Parser)]
#[command(name = "syslens", version, about)]
pub struct Cli {
    /// Emit machine-readable JSON output.
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Supported inspection sections in Phase 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Subcommand)]
pub enum Command {
    /// Quick system summary.
    Minimal,
    /// Full available system report.
    Full,
    /// CPU usage sampling.
    Cpu,
    /// Block devices and mounted filesystems.
    Storage,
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

        let cli_full = Cli::try_parse_from(["syslens", "full", "--json"]).expect("full json");
        assert!(cli_full.json);
        assert_eq!(cli_full.command, Some(Command::Full));
    }
}
