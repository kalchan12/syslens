# syslens — Project State & Defect Catalog

## 1. Current State Overview

- **Version**: 0.1.0
- **Status**: Functional prototype with dual Rust/Bash architecture.
- **Test Coverage**: 0 Rust unit tests; manual script testing.
- **Primary Operational Mode**: Hybrid (invokes `syslens-rust all` first, falls back to pure Bash).

---

## 2. Identified Issues & Defect Registry

| ID | Component | Severity | Description | Status |
|---|---|---|---|---|
| **BUG-01** | `syslens-collect/src/storage.rs` | **Critical** | Inverted Filesystem Usage & Free Calculations in `statvfs` | **Fixed & Verified** |
| **BUG-02** | `syslens-collect/src/all.rs` | **High** | Fragile Error Propagation (`?`) aborts entire static collector | **Fixed & Verified** |
| **BUG-03** | `syslens-collect/src/cpu.rs` | **High** | Potential Underflow Panic on `total_delta - idle_delta` | **Fixed & Verified** |
| **BUG-04** | `syslens` (Line 2115) | **High** | Code Injection / Syntax Break in `cmd_snapshot_diff` via Python string interpolation | **Fixed & Verified** |
| **BUG-05** | `syslens` (Line 1078) | **Medium** | `collect_system_load` bypassed when `rust_collect all` succeeds | **Fixed & Verified** |
| **BUG-06** | `syslens` (Line 485) | **Medium** | Wrong Battery Watt-Hours unit formula (`energy_full * voltage_now`) | **Fixed & Verified** |
| **BUG-07** | `syslens-collect/src/process.rs` | **Low** | Hardcoded `HERTZ = 100.0` instead of dynamic `_SC_CLK_TCK` | **Fixed & Verified** |
| **BUG-08** | `syslens-collect/src/fans.rs` | **Low** | Omission of 0 RPM fans (silent / passive fan modes) | **Fixed & Verified** |
| **BUG-09** | `syslens` (Line 2516) | **Low** | `cmd_menu_snapshot` references undefined local `$args` | **Fixed & Verified** |
| **BUG-10** | `syslens` (Line 2306) | **Low** | Placeholder repository URL in help text | **Fixed & Verified** |
| **BUG-11** | `syslens-collect/src/pci.rs` | **Low** | `splitn(2, ' ')` delimiter fragility on varied `pci.ids` formats | **Fixed & Verified** |
| **BUG-12** | `syslens` (Lines 1815-1912) | **Medium** | Lack of HTML entity escaping in `export_html` | **Fixed & Verified** |

---

## 3. Deep-Dive Defect Analysis

### BUG-01: Inverted Filesystem Usage & Free Calculations
- **File**: `syslens-collect/src/storage.rs` (Lines 240-241 & 199-206)
- **Root Cause**:
  ```rust
  VfsStat {
      total: stat.f_blocks as u64 * frsize,
      free: (stat.f_blocks as u64 - stat.f_bfree as u64) * frsize, // BUG: f_blocks - f_bfree is USED blocks, NOT free!
      avail: stat.f_bavail as u64 * frsize,
  }
  ```
  `stat.free` held the amount of *used* blocks. Subsequently in `collect()`:
  ```rust
  let used_str = human_size_short(stat.total - stat.free); // total - used = free!
  let used = stat.total - stat.free;
  let use_pct = (used * 100 / stat.total) as u32; // calculates (free / total) * 100!
  ```
- **Consequence**: Syslens displays free space in the "Used" column and displays inverted percentages. E.g., a filesystem that is 40% full is reported as 60% used.

---

### BUG-02: Fragile Error Propagation Aborting All Collectors
- **File**: `syslens-collect/src/all.rs` and `temps.rs`, `fans.rs`
- **Root Cause**:
  `all::collect()` invokes `storage::collect()?; temps::collect()?; ...`.
  In `temps.rs`: `fs::read_dir(zone_dir).map_err(...)?` and `fs::read_dir(&hw).map_err(...)?`.
  If a single hwmon sensor is inaccessible (permission denied, virtual machine mock, or transient ACPI node), `temps::collect()` returns `Err` and halts the entire sequence.
- **Consequence**: Fans, USB devices, PCI devices, and processes are completely skipped whenever any thermal sensor fails.

---

### BUG-03: Underflow Panic in CPU Collector
- **File**: `syslens-collect/src/cpu.rs` (Line 41)
- **Root Cause**:
  ```rust
  let usage = (total_delta - idle_delta) * 100 / total_delta;
  ```
  In Linux virtual machines or multi-core SMP systems during a very brief sampling window (30ms), `idle_delta` can transiently exceed `total_delta` due to non-synchronized core stat updates.
- **Consequence**: Under unsigned 64-bit integer arithmetic, `total_delta - idle_delta` causes a panic in debug builds and wraps to `~18446744073709551615` in release builds.

---

### BUG-04: Python Code Injection in Snapshot Diff
- **File**: `syslens` (Line 2115)
- **Root Cause**:
  ```bash
  current = json.loads('''$current_json''')
  ```
  Directly interpolates `$current_json` into a Python script string literal.
- **Consequence**: If any process command line or system metadata contains triple quotes or Python syntax, execution crashes or arbitrary Python commands are executed in the user's shell session.

---

### BUG-05: Missing System Load Telemetry under Native Execution
- **File**: `syslens` (Lines 1078-1086)
- **Root Cause**:
  `collect_system_load` is only called inside the Bash fallback branch (`if ! rust_collect all; then ... fi`).
- **Consequence**: When `syslens-rust all` succeeds, `system.fd_count`, `system.users`, and `system.services_running` are never populated, rendering empty/N/A in `render_system_load()` and `render_all()`.

---

### BUG-06: Battery Watt-Hours Unit Arithmetic
- **File**: `syslens` (Lines 483-488)
- **Root Cause**:
  `total=$((energy_full * voltage_now))`
  In sysfs (`/sys/class/power_supply/BAT*/energy_full`), the value is already in microWatt-hours (`µWh`). Multiplying by `voltage_now` produces `µWh * µV`.
- **Consequence**: Erroneous capacity numbers and arithmetic overflow risks. Also fails to read `charge_full` for systems that report charge rather than energy.

---

## 4. Remediation & Improvement Roadmap

### Phase 1: Core Bug Fixes (Completed)
- [x] Fix `VfsStat` and usage percentage calculations in `storage.rs`.
- [x] Make `all.rs` resilient by logging/ignoring sub-collector errors instead of short-circuiting with `?`.
- [x] Protect `cpu.rs` calculation with `saturating_sub`.
- [x] Pass JSON via standard input in `cmd_snapshot_diff`.
- [x] Call `collect_system_load` unconditionally in `collect_all()`.
- [x] Correct battery unit parsing in `collect_battery` and support AC adapter status.

### Phase 2: Code Quality & Hardening (Completed)
- [x] Add unit tests for `storage.rs`, `cpu.rs`, `process.rs`, and `pci.rs` in `syslens-collect` (12 tests passing).
- [x] Escaping and sanitization in HTML export (`html_escape` helper).
- [x] Query `sysconf(_SC_CLK_TCK)` dynamically in `process.rs`.
- [x] Add support for reading 0 RPM fan states and fallback AC adapter status.
- [x] Fix `printf` formatting `%` escape bug in HTML table headers.

### Phase 3: Architectural Enhancements
- [x] Add `test` and `check` targets to Makefile.
- [ ] Add non-root installation fallback in `install.sh` (`~/.local/bin`).
- [ ] Support native snapshot diff directly in `syslens-rust`.
