pub mod cpu;
pub mod fans;
pub mod pci;
pub mod process;
pub mod storage;
pub mod temps;
pub mod usb;

use crate::model::SystemReport;

/// Collect all Phase 1 telemetry sections into a [`SystemReport`] without letting
/// individual collector failures abort remaining sections.
pub fn collect_all(include_cpu_usage: bool) -> (SystemReport, Vec<String>) {
    let mut report = SystemReport::default();
    let mut warnings = Vec::new();

    if include_cpu_usage {
        match cpu::collect() {
            Ok(cpu) => report.cpu = cpu,
            Err(e) => warnings.push(format!("cpu: {e}")),
        }
    }
    match storage::collect() {
        Ok(storage) => report.storage = storage,
        Err(e) => warnings.push(format!("storage: {e}")),
    }
    match temps::collect() {
        Ok(temps) => report.temps = temps,
        Err(e) => warnings.push(format!("temps: {e}")),
    }
    match fans::collect() {
        Ok(fans) => report.fans = fans,
        Err(e) => warnings.push(format!("fans: {e}")),
    }
    match usb::collect() {
        Ok(usb) => report.usb = usb,
        Err(e) => warnings.push(format!("usb: {e}")),
    }
    match pci::collect() {
        Ok(pci) => report.pci = pci,
        Err(e) => warnings.push(format!("pci: {e}")),
    }
    match process::collect() {
        Ok(processes) => report.processes = processes,
        Err(e) => warnings.push(format!("process: {e}")),
    }

    (report, warnings)
}
