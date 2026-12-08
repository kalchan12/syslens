# PLAN.md — `syslens` Reboot Roadmap (`v0.2.0` → `v1.0.0`)

This plan defines a complete architectural reboot of **syslens** from its `v0.1.0` hybrid Bash + Rust prototype (`2,643`-line `syslens` Bash script + `syslens-collect`) into a **single, ultra-fast, pure-Rust Linux Hardware, Security & Diagnostics Inspector**—designed as the focused companion to **WatchDogX** (`watchdogx`).

---

## 1. Strategic Direction: Keep, Improve, Add, Remove

To make `syslens` genuinely great and avoid overlapping with **WatchDogX** (which owns real-time TUI monitoring and process killing):

### KEEP (Core Identity)
- **Deep Hardware & OS Inventory:** Machine/DMI, Motherboard, BIOS/UEFI, CPU topology/flags/per-core freq, GPU/DRM, PCI device tree (`pci.ids`), USB topology, Displays/EDID, Audio (ALSA/PipeWire/Pulse), Battery/AC, Fans, Thermals, Storage/Filesystems, Network interfaces/gateway, Virtualization.
- **Health & Security Auditing (`doctor` / `audit`):** Threshold and posture checks with clear `✓` / `⚠` / `✗` diagnostics and exit codes suitable for scripts/CI.
- **System Snapshots (`snapshot save | list | diff`):** Track hardware, kernel, storage, and security drift over time.
- **Portable Reports:** Terminal tables, `--json`, `--markdown`, and self-contained dark `--html`.

### REMOVE (Cut Bloat, Fragility & Overlap)
- **Retire `syslens watch` (and live top-process loop):** Real-time monitoring, Braille graphs, and process management belong in **WatchDogX**. Keeping `syslens` focused on **on-demand inspection, auditing, snapshots, and reporting** eliminates redundant code.
- **Retire the 2,643-line monolithic `syslens` Bash script (by Phase 4):** Removes fragile `key=value` stdout IPC, `declare -A SYS=()` stringly-typed lookups, `awk`/`sed` subshells, and `python3` dependencies.
- **Remove `--yaml` / `PyYAML` dependency:** JSON, Markdown, and HTML cover machine-readable and human-readable exports natively in Rust with zero Python runtime requirements.
- **Remove interactive `sudo dmidecode` calls (`syslens` lines 237, 658–661, 674–676):** Read unprivileged `/sys/devices/virtual/dmi/id/*` directly and never block pipelines with `sudo` password prompts (at most allow optional `--sudo` / `sudo -n` if explicitly requested).
- **Remove source-compiling `rustup` + `build-essential` inside `install.sh`:** End-users should install prebuilt `.deb` / `.tar.gz` binaries without downloading a Rust compiler.

### IMPROVE
- **Pure-Rust Single Binary (`syslens`):** Migrate collectors, exporters, `doctor`, and `snapshot diff` from Bash/Python into modular Rust (`src/collectors/`, `src/audit/`, `src/snapshot/`, `src/export/`, `src/render/`).
- **Deterministic Builds & Repo Hygiene:** Track `Cargo.lock` (remove `Cargo.lock` from `.gitignore`), enforce `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and synthetic sysfs/procfs unit tests.
- **Pure-Rust Semantic Snapshot Diffing:** Replace the embedded Python JSON flattener with typed Rust diffing (`Added`, `Removed`, `Changed`) supporting `--json` and colored terminal diffs.

### ADD (High-Value Capabilities)
- **Expanded Security & Host Audit (`syslens audit`):**
  - Listening TCP/UDP ports parsed directly from `/proc/net/tcp`, `/proc/net/tcp6`, `/proc/net/udp`
  - Pending reboot detection (`/var/run/reboot-required`) & failed `systemd` units check (graceful fallback on non-systemd)
  - SSH hardening checks (`/etc/ssh/sshd_config` readable settings), UFW/nftables status, Secure Boot, ASLR, Yama `ptrace_scope`, AppArmor/SELinux
- **Richer Hardware Details in `/sys`:**
  - PCIe link speed & width (`current_link_speed`, `current_link_width`), USB negotiated speed (`speed` Mbps), DRM connector status + VRAM, NVMe model/serial/temperature/wear if exposed in sysfs.
- **First-Class Packaging & Distribution:**
  - `.github/workflows/ci.yml` + `.github/workflows/release.yml` building `.deb` (`cargo-deb`), static `musl` `.tar.gz`, `SHA256SUMS.txt`, man page (`syslens.1`), and one-line `install.sh` (`--deb` or `~/.local/bin`).

---

## 2. Target Pure-Rust Architecture (`v1.0.0`)

```text
syslens/
├── Cargo.toml                 # Lean deps: libc, clap, serde, serde_json (optional ratatui? CLI-first!)
├── Cargo.lock                 # Tracked for reproducible builds
├── AGENT.md / ARCHITECTURE.md / SECURITY.md / PLAN.md
├── install.sh                 # Prebuilt binary (~/.local/bin) + --deb installer
├── packaging/                 # syslens.1 man page, build-deb.sh
├── .github/workflows/         # ci.yml + release.yml
└── src/
    ├── main.rs                # clap CLI entrypoint & subcommand dispatch
    ├── lib.rs                 # Library crate root for integration tests
    ├── cli.rs                 # Subcommands: minimal, full, <section>, doctor/audit, snapshot
    ├── model.rs               # Strongly-typed SystemReport structs (Serialize/Deserialize)
    ├── sysfs.rs               # Safe read_trimmed, read_u64, synthetic test root helpers
    ├── collectors/            # cpu, memory, storage, gpu, pci, usb, battery, fans, temps,
    │                          # network, displays, audio, dmi, os_kernel, virt, security, ports
    ├── audit.rs               # Doctor / security audit rules & severity scoring
    ├── snapshot.rs            # Save/list/semantic-diff under ~/.local/share/syslens/snapshots
    ├── export/                # json.rs, markdown.rs, html.rs (strictly HTML-escaped)
    └── render/                # terminal.rs (clean Unicode tables, bars, NO_COLOR support)
```

---

## 3. Phased Reboot Execution Plan (Commit in Clean Chunks)

### Phase 0 — Repo Hygiene, Baseline & Architecture Docs
- [x] **Verify existing `syslens-collect` build & tests:** Run `cargo test`, `cargo clippy`, `bash -n syslens`, `bash -n install.sh`.
- [x] **Fix immediate `syslens` paper cuts before migration:**
  - Replace `sudo dmidecode` with `sudo -n dmidecode` in `syslens` (or skip if non-interactive).
  - Un-ignore `Cargo.lock` in `.gitignore` and add `/dist/` + `*.deb`.
- [x] **Add CI workflow (`.github/workflows/ci.yml`):** Run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `bash -n`.
- [x] **Sync `AGENT.md` & `ARCHITECTURE.md`** with this reboot plan (removing stale `watch` / `PyYAML` expectations).

**Exit Criteria:** CI passes on `main`, `Cargo.lock` tracked, zero interactive `sudo` hangs.

---

### Phase 1 — Pure-Rust Core Model & Workspace Consolidation (`v0.2.0`)
- [x] **Promote Rust crate to repo root (`Cargo.toml`, `src/lib.rs`, `src/main.rs`):**
  - Keep dependencies minimal (`libc`, `clap`, `serde`, `serde_json`).
  - Define strongly typed `SystemReport` (`#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]`) replacing the flat `key=value` schema internally.
- [x] **Port existing `syslens-collect` modules into `src/collectors/`:**
  - `cpu.rs`, `storage.rs`, `temps.rs`, `fans.rs`, `usb.rs`, `pci.rs`, `process.rs` (summary counts + top N only, no continuous loop).
  - Refactor all sysfs/procfs readers to accept `&Path` roots so every collector has deterministic unit tests using mock temp directories.
- [x] **Add `sysfs.rs` shared helpers** (`read_trimmed`, `read_u64`, `format_bytes`, saturating math) so no parsing logic is duplicated.

**Exit Criteria:** Pure-Rust `syslens` compiles cleanly with unit tests for all ported collectors.

---

### Phase 2 — Migrate Remaining Bash Collectors to Rust (`v0.3.0`)
- [ ] **Hardware & Firmware Collectors:**
  - `dmi.rs`: Product, vendor, motherboard, BIOS/UEFI (`/sys/devices/virtual/dmi/id/*`, `/sys/firmware/efi`, device-tree fallback).
  - `memory.rs`: `/proc/meminfo` (RAM + Swap + Cached/Buffers/Available).
  - `battery.rs`: `/sys/class/power_supply/*` (`energy_*` and `charge_* * voltage_now` Wh + wattage + AC status).
  - `gpu.rs`: `/sys/class/drm/card*` + PCI VGA/3D/Display matching + VRAM.
  - `displays.rs`: `/sys/class/drm/*` EDID/connected status + `/sys/class/backlight/*` (optional `xrandr` fallback only if `DISPLAY` is set).
  - `audio.rs`: `/proc/asound/*` + PCI audio devices + optional `pactl`/`pw-cli` summary.
- [ ] **OS, Network & Virtualization Collectors:**
  - `os_kernel.rs`: `/etc/os-release`, `uname`/kernel release, uptime, boot time, `/proc/cmdline`, loaded modules count (`/proc/modules`).
  - `network.rs`: `/sys/class/net/*` (MAC, operstate, link speed/duplex), `/proc/net/dev` totals, default gateway from `/proc/net/route` (no `ip route` subprocess needed!).
  - `virt.rs`: DMI/CPUID/container detection (`systemd-detect-virt` markers, `/proc/1/cgroup`, `/.dockerenv`).

**Exit Criteria:** `syslens full` and `syslens <section>` run 100% natively in Rust (`< 50ms`) with zero Bash/awk/sed dependencies.

---

### Phase 3 — Security Audit, Listening Ports & Enhanced `doctor` (`v0.4.0`)
- [ ] **Add `ports.rs` (`/proc/net/tcp`, `/proc/net/tcp6`, `/proc/net/udp`):** Parse listening sockets and local bind addresses (`0.0.0.0` vs `127.0.0.1`) natively in Rust.
- [ ] **Expand `security.rs` & `audit.rs`:**
  - ASLR (`/proc/sys/kernel/randomize_va_space`), Yama `ptrace_scope`, AppArmor/SELinux state, Secure Boot EFI var, `/var/run/reboot-required`.
  - Unprivileged SSH config posture summary & firewall status (`ufw` / `nftables` presence).
  - Unified `syslens doctor` (and `syslens audit` alias) with structured `AuditFinding { check, severity, message, remediation }` and `--json` + `--strict` (non-zero exit code on critical findings).

**Exit Criteria:** `syslens doctor --json` and `syslens audit` produce deterministic, tested security & health reports without root.

---

### Phase 4 — Pure-Rust Exporters & Semantic Snapshot Diff (`v0.5.0`)
- [ ] **Terminal Renderer (`src/render/terminal.rs`):**
  - Clean rounded/box Unicode tables, semantic color bars, `NO_COLOR` / `--no-color` support, `minimal`, `full`, and `<section>` subcommands.
- [ ] **Native Exporters (`src/export/`):**
  - `json.rs`: Clean nested `serde_json` output (replacing Python JSON reconstruction).
  - `markdown.rs`: Clean GFM tables for pasting into GitHub issues/docs.
  - `html.rs`: Self-contained dark responsive HTML report with strict `html_escape()` and unit tests against XSS payloads (`<script>`).
- [ ] **Native Snapshot Engine (`src/snapshot.rs`):**
  - `snapshot save` (`0700` dir under `$XDG_DATA_HOME/syslens/snapshots`, canonicalized path validation against traversal).
  - `snapshot list` & `snapshot diff [file]` in **pure Rust** (no `python3` required!), comparing hardware, kernel, disks, listening ports, and security findings.

**Exit Criteria:** Remove legacy `syslens` Bash script and `syslens-collect/` folder once all CLI modes & exports pass parity tests.

---

### Phase 5 — Packaging, Prebuilt Installer & `v1.0.0` Release
- [ ] **Add Debian Packaging & Assets:** `[package.metadata.deb]`, `packaging/syslens.1` man page, `packaging/build-deb.sh`.
- [ ] **Add GitHub Release Workflow (`.github/workflows/release.yml`):** Build `syslens_<ver>_amd64.deb`, static `x86_64-unknown-linux-musl` `.tar.gz`, and `SHA256SUMS.txt` on `v*` tags.
- [ ] **Rewrite `install.sh`:** Download verified prebuilt `.tar.gz` to `~/.local/bin/syslens` (no root/Rust required) or `.deb` via `--deb` + `--uninstall`.
- [ ] **Final Verification & Docs:** Update `README.md`, `ARCHITECTURE.md`, `SECURITY.md`, `STATE.md`, cut `v1.0.0` release.

---

## 4. Guardrails for the Next Session
1. **Keep `WatchDogX` and `syslens` cleanly separated:** Do not re-add `syslens watch` or Ratatui live process killing—`syslens` is for inspection, security auditing, snapshots, and reports.
2. **Keep dependencies lean:** Avoid `tokio`, `sysinfo` (syslens's edge is direct `/proc`/`/sys` + `libc` zero-bloat parsing), or Python runtime helpers.
3. **Commit in clean chunks per phase** and require `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test` before every commit.
