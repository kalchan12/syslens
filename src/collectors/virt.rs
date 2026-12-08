use std::fs;
use std::path::Path;
use std::process::Command;

use crate::model::VirtualizationReport;
use crate::sysfs::read_trimmed;

fn detect_dmi_hypervisor(sys_root: &Path) -> Option<String> {
    let prod =
        read_trimmed(&sys_root.join("devices/virtual/dmi/id/product_name")).unwrap_or_default();
    let vendor =
        read_trimmed(&sys_root.join("devices/virtual/dmi/id/sys_vendor")).unwrap_or_default();
    let combined = format!("{prod} {vendor}");

    if combined.contains("VMware") {
        Some("VMware".into())
    } else if combined.contains("VirtualBox") {
        Some("VirtualBox".into())
    } else if combined.contains("KVM") || combined.contains("QEMU") {
        Some("KVM/QEMU".into())
    } else if combined.contains("Xen") {
        Some("Xen".into())
    } else if combined.contains("Microsoft") || combined.contains("Hyper-V") {
        Some("Hyper-V".into())
    } else if combined.contains("Bochs") {
        Some("Bochs/QEMU".into())
    } else if combined.contains("Amazon EC2") {
        Some("Amazon EC2".into())
    } else if combined.contains("Google") {
        Some("Google Compute".into())
    } else {
        None
    }
}

fn detect_container(root: &Path, proc_root: &Path) -> Option<String> {
    if root.join(".dockerenv").exists() {
        return Some("docker".into());
    }
    if root.join("run/.containerenv").exists() {
        return Some("podman".into());
    }
    if let Some(sd_container) = read_trimmed(&root.join("run/systemd/container")) {
        return Some(sd_container);
    }

    if let Ok(cgroup) = fs::read_to_string(proc_root.join("1/cgroup")) {
        let lower = cgroup.to_ascii_lowercase();
        if lower.contains("kubepods") {
            return Some("kubernetes".into());
        }
        if lower.contains("docker") {
            return Some("docker".into());
        }
        if lower.contains("podman") || lower.contains("libpod") {
            return Some("podman".into());
        }
        if lower.contains("lxc") {
            return Some("lxc".into());
        }
        if lower.contains("containerd") {
            return Some("containerd".into());
        }
    }

    None
}

/// Detect VM hypervisors and containers using sysfs/procfs markers under custom roots.
pub fn collect_from(
    root: &Path,
    sys_root: &Path,
    proc_root: &Path,
    allow_systemd_detect_virt: bool,
) -> Result<VirtualizationReport, String> {
    let mut virt: Option<String> = None;

    if let Ok(cpuinfo) = fs::read_to_string(proc_root.join("cpuinfo")) {
        if cpuinfo
            .lines()
            .any(|l| l.starts_with("flags") && l.split_whitespace().any(|f| f == "hypervisor"))
        {
            virt = Some("hypervisor".into());
        }
    }

    if let Some(dmi_virt) = detect_dmi_hypervisor(sys_root) {
        virt = Some(dmi_virt);
    }

    let container = detect_container(root, proc_root);

    if allow_systemd_detect_virt && virt.as_deref() == Some("hypervisor") && container.is_none() {
        if let Ok(out) = Command::new("systemd-detect-virt").output() {
            if out.status.success() {
                let sdv = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !sdv.is_empty() && sdv != "none" {
                    virt = Some(sdv);
                }
            }
        }
    }

    let virt_type = virt
        .or_else(|| container.clone())
        .unwrap_or_else(|| "none".into());
    let is_vm = virt_type != "none";

    Ok(VirtualizationReport {
        virt_type,
        is_vm,
        container,
    })
}

/// Detect virtualization and container environment on the host.
pub fn collect() -> Result<VirtualizationReport, String> {
    collect_from(Path::new("/"), Path::new("/sys"), Path::new("/proc"), true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysfs::test_util::TestRoot;

    #[test]
    fn test_detect_kvm_vm() {
        let root = TestRoot::new("virt_vm");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");

        root.write("proc/cpuinfo", "flags\t\t: fpu sse hypervisor\n");
        root.write(
            "sys/devices/virtual/dmi/id/product_name",
            "Standard PC (Q35 + ICH9, 2009) QEMU\n",
        );

        let report = collect_from(root.path(), &sys_root, &proc_root, false).expect("virt ok");
        assert_eq!(report.virt_type, "KVM/QEMU");
        assert!(report.is_vm);
        assert_eq!(report.container, None);
    }

    #[test]
    fn test_detect_docker_container() {
        let root = TestRoot::new("virt_docker");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");

        root.write("proc/1/cgroup", "0::/system.slice/docker-abc123.scope\n");

        let report = collect_from(root.path(), &sys_root, &proc_root, false).expect("virt ok");
        assert_eq!(report.container.as_deref(), Some("docker"));
        assert_eq!(report.virt_type, "docker");
        assert!(report.is_vm);
    }

    #[test]
    fn test_detect_bare_metal() {
        let root = TestRoot::new("virt_bare");
        let sys_root = root.mkdir("sys");
        let proc_root = root.mkdir("proc");

        root.write("proc/cpuinfo", "flags\t\t: fpu vme sse avx2\n");
        root.write("sys/devices/virtual/dmi/id/product_name", "MS-7D25\n");

        let report = collect_from(root.path(), &sys_root, &proc_root, false).expect("virt ok");
        assert_eq!(report.virt_type, "none");
        assert!(!report.is_vm);
        assert_eq!(report.container, None);
    }
}
