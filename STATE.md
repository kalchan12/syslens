# syslens — Project State & Defect Catalog (`v1.0.0`)

## 1. Current State Overview

- **Version:** `1.0.0`
- **Architecture:** Single pure-Rust binary (`syslens`) — legacy Bash script and `syslens-collect` helper retired in Phase 4.
- **Dependencies:** `clap`, `libc`, `serde`, `serde_json` (zero Python/Bash runtime dependencies).
- **Test Coverage:** Unit tests across all collectors, sysfs helpers, exporters, terminal renderer, snapshot diffing, and audit rules, plus end-to-end CLI integration tests (`tests/cli_integration.rs`).
- **Packaging & CI:** GitHub Actions CI (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `bash -n install.sh`), release workflow building static `musl` `.tar.gz`, `.deb` (`cargo-deb`), `SHA256SUMS.txt`, and prebuilt `install.sh`.

---

## 2. Historical Defect Registry (`v0.1.0` → `v1.0.0`)

| ID | Component | Severity | Description | Status |
|---|---|---|---|---|
| **BUG-01** | `storage.rs` | **Critical** | Inverted Filesystem Usage & Free Calculations in `statvfs` | **Fixed & Verified** |
| **BUG-02** | `collectors/mod.rs` | **High** | Collector error propagation aborting sibling collectors | **Fixed & Verified** |
| **BUG-03** | `cpu.rs` | **High** | Potential underflow panic on `total_delta - idle_delta` | **Fixed & Verified** |
| **BUG-04** | `snapshot.rs` (legacy `syslens`) | **High** | Python string interpolation code injection in `snapshot diff` | **Eliminated (pure-Rust diff)** |
| **BUG-05** | Legacy `syslens` | **Medium** | `collect_system_load` bypassed on Rust fast-path | **Eliminated (unified Rust collectors)** |
| **BUG-06** | `battery.rs` | **Medium** | Battery Watt-Hours unit formula (`energy_*` vs `charge_* * voltage_now`) | **Fixed & Verified** |
| **BUG-07** | `process.rs` | **Low** | Hardcoded `HERTZ = 100.0` instead of dynamic `_SC_CLK_TCK` | **Fixed & Verified** |
| **BUG-08** | `fans.rs` | **Low** | Omission of 0 RPM fans | **Fixed & Verified** |
| **BUG-09** | Legacy `syslens` | **Low** | Undefined `$args` in interactive menu | **Eliminated (legacy Bash retired)** |
| **BUG-10** | Legacy `syslens` | **Low** | Placeholder repo URL in help text | **Fixed & Verified** |
| **BUG-11** | `pci.rs` | **Low** | `pci.ids` delimiter fragility | **Fixed & Verified** |
| **BUG-12** | `export/html.rs` | **Medium** | HTML entity escaping (`html_escape()`) & XSS tests | **Fixed & Verified** |

---

## 3. Reboot Milestones (Completed)

- [x] **Phase 0:** CI baseline, `Cargo.lock` tracking, non-interactive `sudo -n`, docs sync.
- [x] **Phase 1 (`v0.2.0`):** Root Rust crate, typed `SystemReport`, `sysfs.rs`, ported core collectors with `&Path` tests.
- [x] **Phase 2 (`v0.3.0`):** Pure-Rust hardware, firmware, OS/kernel, network (`/proc/net/route`), and virtualization collectors (`< 35ms` `full` run).
- [x] **Phase 3 (`v0.4.0`):** Native `/proc/net/{tcp,tcp6,udp,udp6}` listening ports, unprivileged security checks, and unified `doctor`/`audit` (`--json`, `--strict`).
- [x] **Phase 4 (`v0.5.0`):** Pure-Rust terminal renderer, JSON/Markdown/HTML exporters, traversal-safe semantic `snapshot` engine, and retirement of legacy Bash/`syslens-collect`.
- [x] **Phase 5 (`v1.0.0`):** Debian packaging, man page (`packaging/syslens.1`), release workflow, SHA-256 verified prebuilt `install.sh`, and `v1.0.0` documentation.
- [x] **Post-v1.0.0 Enhancements (Phases 1–4):** Natural partition ordering, `squashfs`/`iso9660` filtering, `statvfs` inode auditing, `hwmon` driver labels + thermal audits, process idle + RSS tables, `getifaddrs` IPv4/IPv6 + DNS servers, CPU `cpufreq`/ARM support, battery health/cycles, `IdsDb` shared PCI/USB ID resolution, kernel sysctl/CPU mitigation audits, `/etc/passwd` port owners + service labels, identity-keyed snapshot diffs (`show`, two-file `diff`, `prune`), and complete `minimal`/`full`/`audit`/`diff` Markdown & HTML exporters.
