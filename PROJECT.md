# syslens — Project Overview & Specification

## 1. Executive Summary

**syslens** is a lightweight, ultra-fast, cross-distribution Linux system inspection, diagnostics, and monitoring utility. It bridges low-overhead kernel data extraction (`/proc`, `/sys`, sysfs, DMI) with an expressive, zero-dependency terminal presentation layer and structured exports (JSON, YAML, Markdown, HTML).

The project uses a dual-engine architecture:
- **Rust collector (`syslens-collect` / `syslens-rust`)**: A native binary that directly interacts with Linux kernel pseudo-filesystems and system calls (`statvfs`) without invoking heavy userland subprocesses (`lsblk`, `lspci`, `lsusb`, `sensors`, `ps`).
- **Bash orchestration & rendering (`syslens`)**: A modular Bash script that manages configuration, session lifecycle, terminal layout, ANSI colors, Unicode box drawing, interactive menus, health heuristics (`doctor`), live monitoring (`watch`), and diffable snapshots.

---

## 2. Goals and Non-Goals

### Goals
- **Zero Runtime Dependencies**: Run out of the box on standard Linux installations without requiring Python, Perl, `bc`, or third-party crates (libc is the only external dependency).
- **Sub-100ms Execution**: Full hardware and system scan in under 50ms using native compiled collectors.
- **Graceful Degradation**: If the Rust binary is absent or restricted, automatically fall back to pure Bash sysfs reads or standard Linux utilities without crashing.
- **Cross-Distribution Portability**: Seamless support for Debian, Ubuntu, Arch, Fedora, openSUSE, Alpine, Void, and enterprise distros.
- **Structured Data First**: Complete separation between data collection (flat key-value store) and presentation layers.
- **Root-Safe & Non-Invasive**: Read-only operations that do not modify system state or require root privileges for core telemetry.

### Non-Goals
- **No Kernel Modules or eBPF**: Avoid requiring custom kernel headers, root capabilities, or compilation at runtime.
- **Not a Persistent Daemon**: syslens is an on-demand inspection tool and lightweight observer, not a long-term time-series metrics agent like Prometheus or Datadog.
- **No Non-Linux OS Support**: Architecture assumes Linux kernel interfaces (`/proc`, `/sys`).

---

## 3. Directory & File Structure

```
syslens/
├── Makefile                # Build, test, install, clean orchestration
├── install.sh              # Single-line curl/git installer with distro detection
├── README.md               # User documentation and quick start
├── PROJECT.md              # Project goals, scope, and technical roadmap
├── ARCHITECTURE.md         # Component design, data contracts, and pipeline
├── SECURITY.md             # Threat model, input sanitization, and privileges
├── AGENT.md                # Guide and instructions for AI agents working on syslens
├── STATE.md                # Issue tracker, defect catalog, and execution roadmap
├── syslens                 # Main Bash orchestration and rendering script
├── syslens-rust            # Release build of the native collector binary
└── syslens-collect/        # Rust native collector source crate
    ├── Cargo.toml          # Rust package manifest (libc dependency)
    ├── Cargo.lock          # Locked dependencies
    └── src/
        ├── main.rs         # CLI dispatcher for subcommands
        ├── all.rs          # Aggregate static collectors runner
        ├── cpu.rs          # Jitter-free CPU usage calculation via /proc/stat
        ├── storage.rs      # Disks, partitions, and statvfs filesystem usage
        ├── temps.rs        # Thermal zones and hwmon temperature sensors
        ├── fans.rs         # Hwmon fan RPM inputs
        ├── usb.rs          # Sysfs USB device descriptors
        ├── pci.rs          # Sysfs PCI device tree with pci.ids lookup
        └── process.rs      # /proc/[0-9]*/stat and status parser (top CPU/memory)
```

---

## 4. Feature Matrix

| Feature | Description | Implementation |
|---|---|---|
| **Minimal View** | Compact overview of OS, CPU, RAM, root disks, and uptime | Bash + Rust |
| **Full Report** | 21 system sections with Unicode tables and formatted units | Bash + Rust |
| **Section Inspection** | Query individual subsystems (e.g. `syslens cpu`, `syslens storage`) | Bash + Rust |
| **Doctor Mode** | Diagnostic health audit with thresholds (RAM, swap, temps, ASLR, zombies) | Bash (`cmd_doctor`) |
| **Watch Mode** | Live compact dashboard with configurable refresh interval | Bash (`cmd_watch`) |
| **Snapshots** | Save point-in-time system states to JSON and view delta diffs | Bash + Python / Rust |
| **Exporters** | Nested JSON, clean YAML, GitHub-flavored Markdown, and HTML report | Bash / Python |
| **Interactive Menu** | Terminal UI navigation menu with single-key controls | Bash (`cmd_menu`) |

---

## 5. Technology Stack & Invariants

- **Shell**: Bash 4.0+ compatible (`set -uo pipefail`, `shopt -s nullglob`, `LC_ALL=C`).
- **Rust**: Rust 2021 edition, minimal external dependencies (only `libc = "0.2"`).
- **Kernel Interface**: Linux 3.x+ pseudo-filesystems (`/proc`, `/sys`).
- **Data Contract**: Standard stdout key-value stream (`key=value\n`) consumed into associative array `SYS`.
