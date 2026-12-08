# syslens — Architecture Specification

## 1. Architectural Direction (`v0.1.0` → `v1.0.0`)

`syslens` separates **data acquisition** from **auditing, snapshot diffing, and presentation**:
- **Current Baseline (`v0.1.x`):** A hybrid pipeline combining the `syslens-collect` (`syslens-rust`) native binary with the legacy `syslens` Bash wrapper.
- **Target Reboot (`v0.2.0` → `v1.0.0`, see [PLAN.md](PLAN.md)):** A single, pure-Rust binary (`syslens`) with strongly typed `SystemReport` structs, zero Bash/Python runtime dependencies, and clean separation from **WatchDogX** (which owns real-time TUI monitoring and process management).
- **Retired Capabilities:** Live `watch` polling loops and `--yaml` (`PyYAML`) export are retired in favor of on-demand inspection, auditing, snapshots, and native Terminal / JSON / Markdown / HTML outputs.

```mermaid
flowchart TD
    subgraph Data Sources
        P["/proc filesystem<br/>(stat, meminfo, uptime, cpuinfo, net/*)"]
        S["/sys filesystem<br/>(devices, block, class, bus, dmi)"]
        V["Kernel libc calls<br/>(statvfs, uname)"]
        U["Unprivileged fallbacks<br/>(lspci, lsusb, non-interactive checks)"]
    end

    subgraph Collection Layer
        RUST["Rust Collectors<br/>(v0.1.x: syslens-collect; v0.2+: src/collectors/)"]
        BASH_COL["Legacy Bash Collectors (v0.1.x only)<br/>(phased out in Phases 2-4)"]
    end

    subgraph Data Model
        STORE["v0.1.x: SYS associative array (dotted keys)<br/>v0.2+: Typed SystemReport structs"]
    end

    subgraph Presentation & Export Layer
        TUI["Terminal Renderer<br/>(minimal, full, sections)"]
        DOC["Doctor / Audit Engine<br/>(health thresholds & security posture)"]
        EXP["Export Engines<br/>(JSON, Markdown, HTML)"]
        SNAP["Snapshot Engine<br/>(save, list, semantic diff)"]
    end

    P --> RUST
    S --> RUST
    V --> RUST

    P -.-> BASH_COL
    S -.-> BASH_COL
    U -.-> BASH_COL

    RUST --> STORE
    BASH_COL -.-> STORE

    STORE --> TUI
    STORE --> DOC
    STORE --> EXP
    STORE --> SNAP
```

---

## 2. Transitional Data Contract (`v0.1.x`)

Until Phase 4 retires the Bash wrapper, the active `v0.1.x` runtime uses a flat Bash associative array `declare -A SYS=()` populated via `store "$key" "$value"` and read via `get "$key"`.

Keys follow a dotted naming convention:
- Primitive fields: `<subsystem>.<property>` (e.g., `os.pretty_name`, `cpu.logical`).
- Indexed lists: `<subsystem>.<index>.<property>` (e.g., `storage.0.name`, `pci.1.slot`).
- List sizes: `<subsystem>.count` (e.g., `storage.count`, `net.count`).

### Subprocess IPC Protocol (`v0.1.x`)
1. `syslens` executes `$rust_bin <subcommand>` (or `$rust_bin all`).
2. `syslens-rust` writes line-delimited `key=value` pairs to `stdout`:
   ```text
   cpu.usage_percent=12
   storage.0.name=sda
   storage.0.size=931.51G
   storage.count=1
   ```
3. Bash reads `stdout` via process substitution without temporary files.

In Phase 1 (`v0.2.0`), the Rust crate moves to the repo root with a strongly typed `SystemReport` model (`serde::Serialize` / `Deserialize`), eliminating stringly-typed `key=value` IPC once the Bash wrapper is retired in Phase 4.

---

## 3. Collector Layer Design

### Native Rust Collectors (`syslens-collect` → `src/collectors/`)
Written in Rust with minimal dependencies (`libc` in `v0.1.x`; adding only `clap`, `serde`, `serde_json` in `v0.2.0+`):
- **`all` Subcommand (`v0.1.x`):** Single process spawn gathering `storage`, `temps`, `fans`, `usb`, `pci`, and `processes`.
- **`cpu-usage`:** Reads `/proc/stat`, samples over a brief delta window, and computes CPU utilization with saturating math against counter underflow.
- **`storage`:** Reads `/sys/block/*` for drives and partitions, matches mount points from `/proc/mounts`, and calls `libc::statvfs` for filesystem capacity/usage.
- **`temps` & `fans`:** Traverses `/sys/class/thermal/thermal_zone*` and `/sys/class/hwmon/hwmon*`.
- **`usb` & `pci`:** Reads `/sys/bus/usb/devices/` and `/sys/bus/pci/devices/`, resolving PCI IDs against standard distro `pci.ids` paths.
- **`processes`:** Scans `/proc/[0-9]*/{stat,status,cmdline}` for state counts (total, running, zombie) and top CPU/RSS consumers without spawning `ps`.
- **Target `sysfs.rs` Pattern:** Collectors accept `&Path` sysfs/procfs root arguments so all parsers are covered by deterministic unit tests using synthetic temp directories.

### Transitional Bash Path (`v0.1.x`)
When `syslens-rust` is unavailable or for sections not yet ported (DMI, memory, battery, GPU, displays, audio, OS/kernel, network, virtualization—scheduled for Phase 2):
- Reads `/sys` and `/proc` via Bash builtins (`safe_read`, `safe_read_line`).
- Never triggers interactive `sudo` prompts: reads `/sys/devices/virtual/dmi/id/*` directly and uses non-interactive `sudo -n dmidecode` only if available without password prompts.
- Falls back to standard utilities (`ip`, `xrandr`, `sensors`, `lsblk`, `lspci`, `lsusb`, `ps`) only when kernel interfaces are not yet parsed in Rust.

---

## 4. Target Pure-Rust Architecture (`v1.0.0`)

```text
syslens/
├── Cargo.toml                 # Lean deps: libc, clap, serde, serde_json
├── Cargo.lock                 # Tracked for reproducible builds
├── install.sh                 # Prebuilt binary (~/.local/bin) + --deb installer
├── packaging/                 # syslens.1 man page, build-deb.sh
├── .github/workflows/         # ci.yml + release.yml
└── src/
    ├── main.rs                # clap CLI entrypoint & subcommand dispatch
    ├── lib.rs                 # Library crate root for integration tests
    ├── cli.rs                 # Subcommands: minimal, full, <section>, doctor/audit, snapshot
    ├── model.rs               # Strongly-typed SystemReport structs
    ├── sysfs.rs               # Safe read_trimmed, read_u64, synthetic test root helpers
    ├── collectors/            # cpu, memory, storage, gpu, pci, usb, battery, fans, temps,
    │                          # network, displays, audio, dmi, os_kernel, virt, security, ports
    ├── audit.rs               # Doctor / security audit rules & severity scoring
    ├── snapshot.rs            # Save/list/semantic-diff under $XDG_DATA_HOME/syslens/snapshots
    ├── export/                # json.rs, markdown.rs, html.rs (strictly HTML-escaped)
    └── render/                # terminal.rs (Unicode tables, bars, NO_COLOR support)
```

---

## 5. Rendering, Auditing & Export Pipeline

1. **Terminal Rendering:**
   - ANSI colors enabled when stdout is a TTY and `NO_COLOR` / `--no-color` is inactive.
   - Unicode box-drawing tables, proportional usage bars, and colorized thresholds (Green `<60°C`, Yellow `60–79°C`, Red `>=80°C`).
2. **Diagnostics & Security Audit (`doctor` / `audit`):**
   - Evaluates memory/swap pressure (`>75%` warning, `>90%` critical), CPU load vs core count, thermal thresholds, filesystem capacity, battery health/charge, zombie processes, and unprivileged security posture (ASLR, Yama `ptrace_scope`, AppArmor/SELinux, Secure Boot, `/var/run/reboot-required`, listening `/proc/net/*` ports, SSH/firewall checks in Phase 3).
3. **Structured Exporters:**
   - **JSON:** Clean nested JSON output (`serde_json` in target Rust; `v0.1.x` uses `python3`/Bash fallback).
   - **Markdown:** GitHub-flavored Markdown tables and summary blocks.
   - **HTML:** Self-contained dark responsive report with strict HTML escaping against XSS.
4. **Snapshot Engine (`snapshot save | list | diff`):**
   - Stores snapshots in `0700` directories under `$XDG_DATA_HOME/syslens/snapshots` with path validation against traversal, comparing hardware, kernel, storage, ports, and security drift.
