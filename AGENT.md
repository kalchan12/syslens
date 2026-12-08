# syslens — AI Agent Operating Guide

## 1. Role and Mandate

This document serves as the operational guide and invariant handbook for AI agents working on the **syslens** repository.

`syslens` is transitioning from its `v0.1.0` hybrid Bash + Rust (`syslens-collect`) prototype into a **single, pure-Rust Linux Hardware, Security & Diagnostics Inspector** (`v0.2.0` → `v1.0.0`, see [PLAN.md](PLAN.md))—designed as the focused on-demand companion to **WatchDogX** (`watchdogx`).

---

## 2. Invariants & Rules of Engagement

1. **Clean Separation from WatchDogX**:
   - `syslens` owns **on-demand inspection, health/security auditing (`doctor` / `audit`), drift snapshots (`snapshot`), and portable reports** (Terminal, JSON, Markdown, HTML).
   - Do **not** add or re-add `syslens watch`, continuous polling loops, Braille live graphs, or interactive TUI process killing; real-time monitoring belongs in **WatchDogX**.
2. **Transitional Parity (`v0.1.x`) & Pure-Rust Target (`v0.2.0+`)**:
   - While the transitional `syslens` Bash script and `syslens-collect` coexist (Phases 0–3), preserve the `key=value` stdout schema consumed by `SYS["<key>"]`.
   - New features and rewrites must target pure Rust (`PLAN.md`), avoiding new Bash/Python logic and eliminating Python/`PyYAML` (`--yaml` is retired) and source-compiling installers.
3. **Lean Dependencies**:
   - Keep Rust dependencies minimal. Currently `syslens-collect` links only `libc`; the `v0.2.0+` pure-Rust crate is limited to lean core crates (`libc`, `clap`, `serde`, `serde_json`).
   - Do **not** introduce heavy runtimes or wrapper crates (`tokio`, `sysinfo`, `regex`) or Python runtime dependencies.
4. **Resilient, Unprivileged Error Handling**:
   - Never use `.unwrap()` on external file I/O or system parsing in Rust; use `Option`, `Result`, and default fallbacks.
   - Never block pipelines with interactive `sudo` prompts. Prefer unprivileged `/sys/devices/virtual/dmi/id/*` reads; any legacy `dmidecode` fallback must be strictly non-interactive (`sudo -n`).
   - A failure in one collector (e.g. thermal or fan sensors) must **never** abort remaining collectors.
5. **No Side Effects on Target Systems**:
   - `syslens` is strictly a reader (aside from explicit `snapshot save` writes under `$XDG_DATA_HOME/syslens/snapshots`). Never write to `/proc/sys`, alter network state, or kill processes.
6. **Safe Data Serialization & Path Handling**:
   - Escape HTML output strictly against XSS, validate snapshot paths against traversal, and pass structured data cleanly without shell string interpolation into code literals.
7. **Cross-Distro Compatibility & Testability**:
   - Do not assume Debian-specific file locations (`pci.ids` paths, `systemd` availability).
   - Write sysfs/procfs parsers against injectable `&Path` roots so every collector can be deterministically unit-tested with synthetic temp directories.

---

## 3. Build & Test Commands

### Building Rust Collector (`v0.1.x` workspace)
```bash
# Debug build (fast compile)
cd syslens-collect && cargo build

# Release build & binary copy
make build
```

### Running Tests & Static Analysis (CI Gate)
`Cargo.lock` is tracked for deterministic builds. Run all of the following before committing:
```bash
# Formatting, strict Clippy lints, and Rust unit tests
cd syslens-collect && cargo fmt --check
cd syslens-collect && cargo clippy --all-targets -- -D warnings
cd syslens-collect && cargo test

# Bash syntax checks (while legacy scripts remain active)
bash -n syslens
bash -n install.sh
```

### Functional Verification
```bash
# Quick and full system reports
./syslens minimal
./syslens full

# Diagnostic & security checks
./syslens doctor

# Supported portable exports (JSON, Markdown, HTML)
./syslens --json | jq . > /dev/null
./syslens --markdown > /dev/null
./syslens --html > /dev/null
```

---

## 4. Transitional Key-Value Schema Registry (`v0.1.x`)

Until Phase 4 retires the Bash wrapper in favor of typed `SystemReport` structs in Rust, keep `syslens-rust` stdout aligned with the keys consumed by `syslens`:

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
| **Processes** | `process.total` / `running` / `zombie` | Integer | `226`, `1`, `0` |
| | `process.top.<idx>.pid` / `cpu` / `mem` / `cmd` | Mixed | `1024`, `12.5`, `3.2`, `python3` |
| **System** | `system.fd_count` | Integer | `1240` |
| | `system.users` | Integer | `1` |
| | `system.services_running` | Integer | `42` |

---

## 5. Decision Flow for Changes

```mermaid
flowchart TD
    REQ[New Telemetry or Audit Requirement] --> SCOPE{Fits inspection, audit, snapshot, or export?}
    SCOPE -->|No - live TUI or process control| WATCHDOGX[Route to WatchDogX instead]
    SCOPE -->|Yes| SYSFS{Available in /proc, /sys, or libc?}
    SYSFS -->|Yes| RUST_IMPL[Implement in Rust with &Path root for tests]
    SYSFS -->|No| EXT_CHECK{Unprivileged read-only check?}
    EXT_CHECK -->|Yes| RUST_WRAP[Implement safely without interactive sudo]
    EXT_CHECK -->|No| REJECT[Skip or document as unsupported]

    RUST_IMPL --> TEST[Add synthetic root unit tests + run fmt/clippy/test]
    RUST_WRAP --> TEST
    TEST --> RENDER[Update Terminal, Doctor/Audit, Snapshot & JSON/MD/HTML Exporters]
```
