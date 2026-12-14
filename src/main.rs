use clap::Parser;
use serde::Serialize;

use syslens::audit;
use syslens::cli::{Cli, Command, SnapshotAction};
use syslens::collectors;
use syslens::export;
use syslens::render::terminal::{self, Theme};
use syslens::snapshot;

fn emit_section<T: Serialize>(
    cli: &Cli,
    value: &T,
    terminal_render: impl FnOnce() -> String,
) -> Result<(), String> {
    if cli.json {
        println!("{}", export::json::render(value)?);
    } else if cli.markdown || cli.html {
        return Err(
            "--markdown and --html are supported for `minimal`, `full`, `doctor`/`audit`, `snapshot show`, and `snapshot diff`"
                .into(),
        );
    } else {
        print!("{}", terminal_render());
    }
    Ok(())
}

fn emit_full_or_minimal(
    cli: &Cli,
    is_minimal: bool,
    report: &syslens::model::SystemReport,
    theme: Theme,
) -> Result<(), String> {
    if cli.json {
        println!("{}", export::json::render(report)?);
    } else if cli.markdown {
        if is_minimal {
            print!("{}", export::markdown::render_minimal(report));
        } else {
            print!("{}", export::markdown::render_full(report));
        }
    } else if cli.html {
        if is_minimal {
            print!("{}", export::html::render_minimal(report));
        } else {
            print!("{}", export::html::render_full(report));
        }
    } else if is_minimal {
        print!("{}", terminal::render_minimal(report, theme));
    } else {
        print!("{}", terminal::render_full(report, theme));
    }
    Ok(())
}

fn run(cli: Cli) -> Result<i32, String> {
    let theme = Theme::detect(cli.no_color);
    let cmd = cli.command.clone().unwrap_or(Command::Full);

    match cmd {
        Command::Minimal | Command::Full => {
            let (report, warnings) = collectors::collect_all(true);
            for w in &warnings {
                eprintln!("syslens warning: {w}");
            }
            emit_full_or_minimal(&cli, cmd == Command::Minimal, &report, theme)?;
        }
        Command::Os => {
            let (os, _) = collectors::os_kernel::collect()?;
            emit_section(&cli, &os, || terminal::render_os(&os, theme))?;
        }
        Command::Kernel => {
            let (_, kernel) = collectors::os_kernel::collect()?;
            emit_section(&cli, &kernel, || terminal::render_kernel(&kernel, theme))?;
        }
        Command::Dmi => {
            let dmi = collectors::dmi::collect()?;
            emit_section(&cli, &dmi, || terminal::render_dmi(&dmi, theme))?;
        }
        Command::Virt => {
            let virt = collectors::virt::collect()?;
            emit_section(&cli, &virt, || terminal::render_virt(&virt, theme))?;
        }
        Command::Cpu => {
            let cpu = collectors::cpu::collect()?;
            emit_section(&cli, &cpu, || terminal::render_cpu(&cpu, theme))?;
        }
        Command::Memory => {
            let mem = collectors::memory::collect()?;
            emit_section(&cli, &mem, || terminal::render_memory(&mem, theme))?;
        }
        Command::Gpu => {
            let pci = collectors::pci::collect()?;
            let gpus = collectors::gpu::collect(&pci)?;
            emit_section(&cli, &gpus, || terminal::render_gpu(&gpus, theme))?;
        }
        Command::Displays => {
            let displays = collectors::displays::collect()?;
            emit_section(&cli, &displays, || {
                terminal::render_displays(&displays, theme)
            })?;
        }
        Command::Audio => {
            let pci = collectors::pci::collect()?;
            let audio = collectors::audio::collect(&pci)?;
            emit_section(&cli, &audio, || terminal::render_audio(&audio, theme))?;
        }
        Command::Storage => {
            let storage = collectors::storage::collect()?;
            emit_section(&cli, &storage, || terminal::render_storage(&storage, theme))?;
        }
        Command::Network => {
            let net = collectors::network::collect()?;
            emit_section(&cli, &net, || terminal::render_network(&net, theme))?;
        }
        Command::Ports => {
            let ports = collectors::ports::collect()?;
            emit_section(&cli, &ports, || terminal::render_ports(&ports, theme))?;
        }
        Command::Battery => {
            let power = collectors::battery::collect()?;
            emit_section(&cli, &power, || terminal::render_power(&power, theme))?;
        }
        Command::Temps => {
            let temps = collectors::temps::collect()?;
            emit_section(&cli, &temps, || terminal::render_temps(&temps, theme))?;
        }
        Command::Fans => {
            let fans = collectors::fans::collect()?;
            emit_section(&cli, &fans, || terminal::render_fans(&fans, theme))?;
        }
        Command::Usb => {
            let usb = collectors::usb::collect()?;
            emit_section(&cli, &usb, || terminal::render_usb(&usb, theme))?;
        }
        Command::Pci => {
            let pci = collectors::pci::collect()?;
            emit_section(&cli, &pci, || terminal::render_pci(&pci, theme))?;
        }
        Command::Processes => {
            let procs = collectors::process::collect()?;
            emit_section(&cli, &procs, || terminal::render_processes(&procs, theme))?;
        }
        Command::Security => {
            let sec = collectors::security::collect()?;
            emit_section(&cli, &sec, || terminal::render_security(&sec, theme))?;
        }
        Command::Doctor => {
            let (report, warnings) = collectors::collect_all(false);
            for w in &warnings {
                eprintln!("syslens warning: {w}");
            }
            let audit_report = audit::evaluate(&report);
            if cli.json {
                println!("{}", export::json::render(&audit_report)?);
            } else if cli.markdown {
                print!("{}", export::markdown::render_audit(&audit_report));
            } else if cli.html {
                print!("{}", export::html::render_audit(&audit_report));
            } else {
                print!("{}", terminal::render_audit(&audit_report, theme));
            }
            if cli.strict && audit_report.critical_count > 0 {
                return Ok(1);
            }
        }
        Command::Snapshot { ref action } => {
            let snap_dir = snapshot::default_snapshot_dir()?;
            match action {
                SnapshotAction::Save => {
                    let (report, warnings) = collectors::collect_all(false);
                    for w in &warnings {
                        eprintln!("syslens warning: {w}");
                    }
                    let saved = snapshot::save(&snap_dir, &report)?;
                    if cli.json {
                        println!(
                            "{}",
                            export::json::render(&serde_json::json!({ "saved": saved }))?
                        );
                    } else {
                        println!("✓ Snapshot saved: {}", saved.display());
                    }
                }
                SnapshotAction::List => {
                    let items = snapshot::list(&snap_dir)?;
                    if cli.json {
                        println!("{}", export::json::render(&items)?);
                    } else {
                        print!("{}", terminal::render_snapshot_list(&items, theme));
                    }
                }
                SnapshotAction::Show { file } => {
                    let (_, report) = snapshot::load_snapshot(&snap_dir, file.as_deref())?;
                    emit_full_or_minimal(&cli, false, &report, theme)?;
                }
                SnapshotAction::Diff { file, other } => {
                    let diff = match (file.as_deref(), other.as_deref()) {
                        (Some(old_file), Some(new_file)) => {
                            snapshot::diff_between_files(&snap_dir, old_file, new_file)?
                        }
                        _ => {
                            let (report, warnings) = collectors::collect_all(false);
                            for w in &warnings {
                                eprintln!("syslens warning: {w}");
                            }
                            snapshot::diff_against_file(&snap_dir, file.as_deref(), &report)?
                        }
                    };
                    if cli.json {
                        println!("{}", export::json::render(&diff)?);
                    } else if cli.markdown {
                        print!("{}", export::markdown::render_snapshot_diff(&diff));
                    } else if cli.html {
                        print!("{}", export::html::render_snapshot_diff(&diff));
                    } else {
                        print!("{}", terminal::render_snapshot_diff(&diff, theme));
                    }
                }
                SnapshotAction::Prune { keep } => {
                    let removed = snapshot::prune(&snap_dir, *keep)?;
                    if cli.json {
                        println!(
                            "{}",
                            export::json::render(&serde_json::json!({
                                "kept": keep,
                                "removed_count": removed.len(),
                                "removed": removed,
                            }))?
                        );
                    } else if removed.is_empty() {
                        println!("✓ Nothing to prune (keeping up to {keep} snapshots).");
                    } else {
                        println!("✓ Pruned {} old snapshot(s).", removed.len());
                    }
                }
            }
        }
    }

    Ok(0)
}

fn main() {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) if code != 0 => std::process::exit(code),
        Ok(_) => {}
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    }
}
