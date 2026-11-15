use crate::{fans, pci, process, storage, temps, usb};

pub fn collect() -> Result<(), String> {
    let mut errors: Vec<String> = Vec::new();

    if let Err(e) = storage::collect() {
        errors.push(format!("storage: {e}"));
    }
    if let Err(e) = temps::collect() {
        errors.push(format!("temps: {e}"));
    }
    if let Err(e) = fans::collect() {
        errors.push(format!("fans: {e}"));
    }
    if let Err(e) = usb::collect() {
        errors.push(format!("usb: {e}"));
    }
    if let Err(e) = pci::collect() {
        errors.push(format!("pci: {e}"));
    }
    if let Err(e) = process::collect() {
        errors.push(format!("process: {e}"));
    }

    // Warnings are written to stderr so they don't pollute the key=value protocol on stdout
    for err in &errors {
        eprintln!("syslens-collect warning: {err}");
    }

    Ok(())
}
