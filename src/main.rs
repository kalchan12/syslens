use clap::Parser;
use serde::Serialize;

use syslens::cli::{Cli, Command};
use syslens::collectors;

fn print_json<T: Serialize>(value: &T) -> Result<(), String> {
    let out = serde_json::to_string_pretty(value)
        .map_err(|e| format!("failed to serialize JSON output: {e}"))?;
    println!("{out}");
    Ok(())
}

fn run(cli: Cli) -> Result<(), String> {
    let cmd = cli.command.unwrap_or(Command::Full);

    match cmd {
        Command::Minimal | Command::Full => {
            let (report, warnings) = collectors::collect_all(true);
            for w in &warnings {
                eprintln!("syslens warning: {w}");
            }
            if cli.json {
                print_json(&report)?;
            } else {
                println!(
                    "syslens v{} — CPU: {}% | Disks: {} | FS: {} | Temps: {} | Fans: {} | USB: {} | PCI: {} | Procs: {}",
                    env!("CARGO_PKG_VERSION"),
                    report.cpu.usage_percent.map_or_else(|| "?".to_string(), |u| u.to_string()),
                    report.storage.disks.len(),
                    report.storage.filesystems.len(),
                    report.temps.zones.len() + report.temps.hwmon.len(),
                    report.fans.len(),
                    report.usb.len(),
                    report.pci.len(),
                    report.processes.total,
                );
            }
        }
        Command::Cpu => {
            let cpu = collectors::cpu::collect()?;
            if cli.json {
                print_json(&cpu)?;
            } else if let Some(pct) = cpu.usage_percent {
                println!("CPU Usage: {pct}%");
            }
        }
        Command::Storage => {
            let storage = collectors::storage::collect()?;
            if cli.json {
                print_json(&storage)?;
            } else {
                for disk in &storage.disks {
                    println!(
                        "{}: {} ({})",
                        disk.name,
                        disk.size_human,
                        disk.model.as_deref().unwrap_or("unknown")
                    );
                }
                for fs in &storage.filesystems {
                    println!(
                        "{} -> {} ({}/{} {}%)",
                        fs.device, fs.mount_point, fs.used_human, fs.total_human, fs.use_percent
                    );
                }
            }
        }
        Command::Temps => {
            let temps = collectors::temps::collect()?;
            if cli.json {
                print_json(&temps)?;
            } else {
                for z in &temps.zones {
                    println!("{}: {:.1} C", z.name, z.celsius);
                }
                for h in &temps.hwmon {
                    let label = h.label.as_deref().unwrap_or(&h.sensor);
                    println!("{}/{}: {:.1} C", h.chip, label, h.celsius);
                }
            }
        }
        Command::Fans => {
            let fans = collectors::fans::collect()?;
            if cli.json {
                print_json(&fans)?;
            } else {
                for f in &fans {
                    println!("{} ({}/{}): {} RPM", f.name, f.chip, f.sensor, f.rpm);
                }
            }
        }
        Command::Usb => {
            let usb = collectors::usb::collect()?;
            if cli.json {
                print_json(&usb)?;
            } else {
                for u in &usb {
                    println!(
                        "Bus {} Dev {}: {}:{} {}",
                        u.bus, u.device, u.vendor_id, u.product_id, u.description
                    );
                }
            }
        }
        Command::Pci => {
            let pci = collectors::pci::collect()?;
            if cli.json {
                print_json(&pci)?;
            } else {
                for p in &pci {
                    println!("{} {}", p.slot, p.description);
                }
            }
        }
        Command::Processes => {
            let procs = collectors::process::collect()?;
            if cli.json {
                print_json(&procs)?;
            } else {
                println!(
                    "Processes: {} total ({} running, {} sleeping, {} zombie, {} stopped)",
                    procs.total, procs.running, procs.sleeping, procs.zombie, procs.stopped
                );
                for p in &procs.top_cpu {
                    println!(
                        "  PID {:>6}  CPU {:>5.1}%  MEM {:>5.1}%  {}",
                        p.pid, p.cpu_percent, p.mem_percent, p.command
                    );
                }
            }
        }
    }

    Ok(())
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
