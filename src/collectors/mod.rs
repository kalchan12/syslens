pub mod audio;
pub mod battery;
pub mod cpu;
pub mod displays;
pub mod dmi;
pub mod fans;
pub mod gpu;
pub mod memory;
pub mod network;
pub mod os_kernel;
pub mod pci;
pub mod ports;
pub mod process;
pub mod security;
pub mod storage;
pub mod temps;
pub mod usb;
pub mod virt;

use crate::model::SystemReport;

/// Collect all available telemetry sections into a [`SystemReport`] without letting
/// individual collector failures abort remaining sections.
pub fn collect_all(include_cpu_usage: bool) -> (SystemReport, Vec<String>) {
    let mut report = SystemReport::default();
    let mut warnings = Vec::new();

    let cpu_start = std::time::Instant::now();
    let cpu_sample1 = if include_cpu_usage {
        match cpu::read_cpu_sample(std::path::Path::new("/proc")) {
            Ok(sample) => Some(sample),
            Err(e) => {
                warnings.push(format!("cpu: {e}"));
                None
            }
        }
    } else {
        None
    };

    match os_kernel::collect() {
        Ok((os, kernel)) => {
            report.os = os;
            report.kernel = kernel;
        }
        Err(e) => warnings.push(format!("os_kernel: {e}")),
    }

    match dmi::collect() {
        Ok(dmi) => report.dmi = dmi,
        Err(e) => warnings.push(format!("dmi: {e}")),
    }

    match virt::collect() {
        Ok(virt) => report.virtualization = virt,
        Err(e) => warnings.push(format!("virt: {e}")),
    }

    match memory::collect() {
        Ok(mem) => report.memory = mem,
        Err(e) => warnings.push(format!("memory: {e}")),
    }

    match pci::collect() {
        Ok(pci) => report.pci = pci,
        Err(e) => warnings.push(format!("pci: {e}")),
    }

    match gpu::collect(&report.pci) {
        Ok(gpu) => report.gpu = gpu,
        Err(e) => warnings.push(format!("gpu: {e}")),
    }

    match displays::collect() {
        Ok(displays) => report.displays = displays,
        Err(e) => warnings.push(format!("displays: {e}")),
    }

    match audio::collect(&report.pci) {
        Ok(audio) => report.audio = audio,
        Err(e) => warnings.push(format!("audio: {e}")),
    }

    match storage::collect() {
        Ok(storage) => report.storage = storage,
        Err(e) => warnings.push(format!("storage: {e}")),
    }

    match network::collect() {
        Ok(network) => report.network = network,
        Err(e) => warnings.push(format!("network: {e}")),
    }

    match ports::collect() {
        Ok(ports) => report.ports = ports,
        Err(e) => warnings.push(format!("ports: {e}")),
    }

    match battery::collect() {
        Ok(power) => report.power = power,
        Err(e) => warnings.push(format!("power: {e}")),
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

    match process::collect() {
        Ok(processes) => report.processes = processes,
        Err(e) => warnings.push(format!("process: {e}")),
    }

    match security::collect() {
        Ok(security) => report.security = security,
        Err(e) => warnings.push(format!("security: {e}")),
    }

    if let Some(sample1) = cpu_sample1 {
        let min_window = std::time::Duration::from_millis(30);
        if let Some(remaining) = min_window.checked_sub(cpu_start.elapsed()) {
            std::thread::sleep(remaining);
        }
        match cpu::collect_with_prev_sample(
            std::path::Path::new("/sys"),
            std::path::Path::new("/proc"),
            Some(sample1),
        ) {
            Ok(cpu) => report.cpu = cpu,
            Err(e) => warnings.push(format!("cpu: {e}")),
        }
    } else {
        match cpu::collect_with_prev_sample(
            std::path::Path::new("/sys"),
            std::path::Path::new("/proc"),
            None,
        ) {
            Ok(cpu) => report.cpu = cpu,
            Err(e) => warnings.push(format!("cpu: {e}")),
        }
    }

    (report, warnings)
}
