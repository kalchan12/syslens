use clap::{Parser, Subcommand};

/// Pure-Rust Linux hardware, security & diagnostics inspector (`v1.0.0`).
#[derive(Debug, Parser)]
#[command(name = "syslens", version, about)]
pub struct Cli {
    /// Emit machine-readable JSON output.
    #[arg(long, global = true, conflicts_with_all = ["markdown", "html"])]
    pub json: bool,

    /// Emit GitHub-Flavored Markdown report.
    #[arg(long, global = true, conflicts_with_all = ["json", "html"])]
    pub markdown: bool,

    /// Emit self-contained dark HTML report.
    #[arg(long, global = true, conflicts_with_all = ["json", "markdown"])]
    pub html: bool,

    /// Disable ANSI color sequences in terminal output.
    #[arg(long, global = true)]
    pub no_color: bool,

    /// Exit with non-zero status if `doctor` / `audit` reports critical findings.
    #[arg(long, global = true)]
    pub strict: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

/// Supported inspection, audit, and snapshot commands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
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
    /// Save, list, and diff system snapshots.
    Snapshot {
        #[command(subcommand)]
        action: SnapshotAction,
    },
}

/// Snapshot management subcommands.
#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub enum SnapshotAction {
    /// Save a new snapshot to `$XDG_DATA_HOME/syslens/snapshots`.
    Save,
    /// List saved snapshots.
    List,
    /// Display a saved snapshot (latest if omitted).
    Show {
        /// Optional snapshot filename or path inside the snapshot directory.
        file: Option<String>,
    },
    /// Compare a saved snapshot against the current system, or compare two saved snapshots.
    Diff {
        /// Baseline snapshot filename or path (latest if omitted).
        file: Option<String>,
        /// Optional second snapshot filename or path to compare against `file` instead of the live host.
        other: Option<String>,
    },
    /// Delete old snapshots, keeping the newest `--keep` snapshots.
    Prune {
        /// Number of most-recent snapshots to keep.
        #[arg(long, default_value_t = 10)]
        keep: usize,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parses_exports_and_snapshot() {
        let cli_md = Cli::try_parse_from(["syslens", "--markdown"]).expect("markdown flag");
        assert!(cli_md.markdown);
        assert!(!cli_md.json);

        let cli_html =
            Cli::try_parse_from(["syslens", "full", "--html", "--no-color"]).expect("html flag");
        assert!(cli_html.html);
        assert!(cli_html.no_color);

        let cli_snap =
            Cli::try_parse_from(["syslens", "snapshot", "diff", "baseline.json"]).expect("snap");
        assert_eq!(
            cli_snap.command,
            Some(Command::Snapshot {
                action: SnapshotAction::Diff {
                    file: Some("baseline.json".into()),
                    other: None,
                }
            })
        );

        let cli_two =
            Cli::try_parse_from(["syslens", "snapshot", "diff", "a.json", "b.json"]).expect("two");
        assert_eq!(
            cli_two.command,
            Some(Command::Snapshot {
                action: SnapshotAction::Diff {
                    file: Some("a.json".into()),
                    other: Some("b.json".into()),
                }
            })
        );

        let cli_prune =
            Cli::try_parse_from(["syslens", "snapshot", "prune", "--keep", "5"]).expect("prune");
        assert_eq!(
            cli_prune.command,
            Some(Command::Snapshot {
                action: SnapshotAction::Prune { keep: 5 }
            })
        );

        assert!(Cli::try_parse_from(["syslens", "--json", "--html"]).is_err());
    }
}
