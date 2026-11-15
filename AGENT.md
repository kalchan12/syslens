# syslens — AI Agent Operating Guide

## 1. Role and Mandate

This document serves as the operational guide and invariant handbook for AI agents working on the **syslens** repository. Whenever working in this repository, agents must preserve system stability, adhere to the architectural contract between Rust and Bash, and maintain zero-external-dependency purity.

---

## 2. Invariants & Rules of Engagement

1. **Dual Implementation Parity**:
   - Every metric provided by `syslens-rust` must have an equivalent fallback in `syslens` (Bash) when feasible.
   - The stdout output of `syslens-rust` must match the key schema consumed by `SYS["<key>"]` in Bash.
2. **Never Add Heavy Third-Party Crates**:
   - `syslens-collect/Cargo.toml` must remain minimal. Do NOT add heavy crates (e.g. `tokio`, `serde`, `sysinfo`, `regex`, `clap`) unless explicitly directed. Syslens is fast specifically because it directly parses kernel interfaces and links only to `libc`.
3. **Resilient Error Handling**:
   - Never use `.unwrap()` on external file I/O or system parsing in Rust; use `Option`, `Result`, and default fallback values.
   - In `all.rs`, a failure in one collector (e.g. thermal or fan sensors) must **never** abort remaining collectors.
4. **No Side Effects on Target Systems**:
   - Syslens is strictly a reader. Never add code that writes to `/proc/sys`, alters network states, modifies filesystems, or kills processes.
5. **Safe Data Serialization**:
   - When passing strings between Bash, Python, or external processes, never rely on shell string interpolation into code literals. Pass structured data via standard input (`stdin`).
6. **Cross-Distro Compatibility**:
   - Do not assume Debian-specific file locations (e.g. `pci.ids` path). Support standard search paths across Arch, Fedora, openSUSE, and Debian.

---

## 3. Build & Test Commands

### Building Rust Collector
```bash
# Debug build (fast compile)
cd syslens-collect && cargo build

# Release build & binary copy
cd syslens-collect && cargo build --release && cp target/release/syslens-collect ../syslens-rust

# Using project Makefile
make build
```

### Running Tests & Static Analysis
```bash
# Rust unit & integration tests
cd syslens-collect && cargo test

# Rust clippy checks
cd syslens-collect && cargo clippy --all-targets -- -D warnings

# Bash syntax check
bash -n syslens
bash -n install.sh
```

### Functional Verification
```bash
# Quick validation
./syslens minimal

# Complete validation
./syslens full

# Diagnostic check
./syslens doctor

# Formatted exports check
./syslens --json | jq . > /dev/null
./syslens --markdown > /dev/null
```

---

## 4. Key-Value Schema Registry

When adding or modifying collectors, update this registry to ensure alignment between Rust and Bash:

| Subsystem | Dotted Key Pattern | Value Type | Example |
|---|---|---|---|
| **CPU** | `cpu.usage_percent` | Integer (0-100) | `15` |
| **Storage** | `storage.<idx>.name` | String | `sda` |
| | `storage.<idx>.size` | String (Human) | `931.51G` |
| | `storage.<idx>.model` | String | `Samsung SSD 870` |
| | `storage.<idx>.partition.<pidx>.name` | String | `sda1` |
| | `storage.<idx>.partition.<pidx>.mount` | String | `/boot/efi` |
| | `fs.<idx>.filesystem` | String | `/dev/sda9` |
| | `fs.<idx>.size` / `used` / `avail` | String | `201.67G`, `101.91G` |
| | `fs.<idx>.use_pct` | Integer (0-100) | `50` |
| **Temps** | `temp.<idx>.name` | String | `acpitz` |
| | `temp.<idx>.celsius` | Decimal String | `42.0` |
| | `temp.hwmon.<hw>.<stem>.celsius` | Decimal String | `45.5` |
| **Fans** | `fan.<idx>.name` | String | `Fan 1` |
| | `fan.<idx>.rpm` | Integer | `1850` |
| **USB** | `usb.<idx>.bus` / `device` / `id` | String | `001:002`, `046d:c534` |
| | `usb.<idx>.description` | String | `Logitech USB Receiver` |
| **PCI** | `pci.<idx>.slot` | String | `00:02.0` |
| | `pci.<idx>.description` | String | `VGA compatible controller: Intel...` |
| **Processes**| `process.total` / `running` / `zombie` | Integer | `226`, `1`, `0` |
| | `process.top.<idx>.pid` / `cpu` / `mem` / `cmd`| Mixed | `1024`, `12.5`, `3.2`, `python3` |
| **System** | `system.fd_count` | Integer | `1240` |
| | `system.users` | Integer | `1` |
| | `system.services_running` | Integer | `42` |

---

## 5. Decision Flow for New Features

```mermaid
flowchart TD
    REQ[New Telemetry Requirement] --> CHECK_SYSFS{Available in /proc or /sys?}
    CHECK_SYSFS -->|Yes| RUST_IMPL[Implement in syslens-collect/*.rs]
    CHECK_SYSFS -->|No| EXT_CHECK{Standard CLI tool exists?}
    EXT_CHECK -->|Yes| BASH_EXT[Implement in syslens via CLI wrapper]
    EXT_CHECK -->|No| REJECT[Reject or document as unsupported]

    RUST_IMPL --> BASH_FALLBACK[Implement Bash sysfs fallback in syslens]
    BASH_FALLBACK --> TEST_RUST[Verify Rust stdout matches schema]
    BASH_EXT --> TEST_BASH[Verify Bash store matches schema]
    TEST_RUST --> RENDER[Update Terminal Renderers, Exporters & Doctor]
    TEST_BASH --> RENDER
```
