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
                    "syslens v{} — {} | Kernel {} | CPU: {}% | Mem: {} | Disks: {} | Net: {} | PCI: {} | Procs: {}",
                    env!("CARGO_PKG_VERSION"),
                    report.os.pretty_name.as_deref().unwrap_or(&report.os.hostname),
                    report.kernel.release,
                    report
                        .cpu
                        .usage_percent
                        .map_or_else(|| "?".to_string(), |u| u.to_string()),
                    report.memory.human,
                    report.storage.disks.len(),
                    report.network.interfaces.len(),
                    report.pci.len(),
                    report.processes.total,
                );
            }
        }
        Command::Os => {
            let (os, _) = collectors::os_kernel::collect()?;
            if cli.json {
                print_json(&os)?;
            } else {
                println!(
                    "{} ({}) on {} [{}]",
                    os.pretty_name.as_deref().unwrap_or("Linux"),
                    os.arch,
                    os.hostname,
                    os.shell.as_deref().unwrap_or("sh")
                );
            }
        }
        Command::Kernel => {
            let (_, kernel) = collectors::os_kernel::collect()?;
            if cli.json {
                print_json(&kernel)?;
            } else {
                println!(
                    "{} {} ({}) | Uptime: {} | Modules: {}",
                    kernel.name,
                    kernel.release,
                    kernel.machine,
                    kernel.uptime_display,
                    kernel.loaded_modules
                );
            }
        }
        Command::Dmi => {
            let dmi = collectors::dmi::collect()?;
            if cli.json {
                print_json(&dmi)?;
            } else {
                println!(
                    "{} {} | Board: {} | BIOS: {} ({})",
                    dmi.sys_vendor.as_deref().unwrap_or("unknown"),
                    dmi.product_name.as_deref().unwrap_or("unknown"),
                    dmi.board_name.as_deref().unwrap_or("unknown"),
                    dmi.bios_version.as_deref().unwrap_or("unknown"),
                    dmi.boot_mode
                );
            }
        }
        Command::Virt => {
            let virt = collectors::virt::collect()?;
            if cli.json {
                print_json(&virt)?;
            } else {
                println!(
                    "Virtualization: {} (vm={}, container={})",
                    virt.virt_type,
                    virt.is_vm,
                    virt.container.as_deref().unwrap_or("none")
                );
            }
        }
        Command::Cpu => {
            let cpu = collectors::cpu::collect()?;
            if cli.json {
                print_json(&cpu)?;
            } else {
                println!(
                    "{} ({}C/{}T) — Usage: {}% | Load: {:.2} {:.2} {:.2}",
                    cpu.model.as_deref().unwrap_or("Unknown CPU"),
                    cpu.physical_cores,
                    cpu.logical_cores,
                    cpu.usage_percent
                        .map_or_else(|| "?".to_string(), |u| u.to_string()),
                    cpu.load_avg_1m,
                    cpu.load_avg_5m,
                    cpu.load_avg_15m
                );
            }
        }
        Command::Memory => {
            let mem = collectors::memory::collect()?;
            if cli.json {
                print_json(&mem)?;
            } else {
                println!(
                    "Memory: {} ({}%) | Swap: {}/{} MB ({}%)",
                    mem.human,
                    mem.use_percent,
                    mem.swap_used_kb / 1024,
                    mem.swap_total_kb / 1024,
                    mem.swap_use_percent
                );
            }
        }
        Command::Gpu => {
            let pci = collectors::pci::collect()?;
            let gpus = collectors::gpu::collect(&pci)?;
            if cli.json {
                print_json(&gpus)?;
            } else {
                for g in &gpus {
                    println!(
                        "{} [driver: {}, vram: {} MB]",
                        g.description,
                        g.driver.as_deref().unwrap_or("unknown"),
                        g.vram_mb.map_or_else(|| "?".to_string(), |v| v.to_string())
                    );
                }
            }
        }
        Command::Displays => {
            let displays = collectors::displays::collect()?;
            if cli.json {
                print_json(&displays)?;
            } else {
                for c in &displays.connectors {
                    println!(
                        "{}: {} ({})",
                        c.name,
                        c.status,
                        c.resolution.as_deref().unwrap_or("auto")
                    );
                }
            }
        }
        Command::Audio => {
            let pci = collectors::pci::collect()?;
            let audio = collectors::audio::collect(&pci)?;
            if cli.json {
                print_json(&audio)?;
            } else {
                for dev in &audio.pci_devices {
                    println!("{} {}", dev.slot, dev.description);
                }
                for card in &audio.alsa_cards {
                    println!("ALSA: {card}");
                }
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
        Command::Network => {
            let net = collectors::network::collect()?;
            if cli.json {
                print_json(&net)?;
            } else {
                for iface in &net.interfaces {
                    println!(
                        "{}: {} (mac={}, speed={})",
                        iface.name,
                        iface.operstate,
                        iface.mac_address.as_deref().unwrap_or("?"),
                        iface
                            .speed_mbps
                            .map_or_else(|| "?".to_string(), |s| format!("{s}Mb/s"))
                    );
                }
                if let Some(gw) = &net.default_gateway {
                    println!(
                        "Default Gateway: {gw} via {}",
                        net.default_interface.as_deref().unwrap_or("?")
                    );
                }
            }
        }
        Command::Battery => {
            let power = collectors::battery::collect()?;
            if cli.json {
                print_json(&power)?;
            } else {
                for b in &power.batteries {
                    println!(
                        "{}: {} ({}%)",
                        b.name,
                        b.status,
                        b.capacity_percent
                            .map_or_else(|| "?".to_string(), |c| c.to_string())
                    );
                }
                for ac in &power.ac_adapters {
                    println!(
                        "{}: {}",
                        ac.name,
                        if ac.online { "online" } else { "offline" }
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
