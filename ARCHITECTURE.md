# syslens — Architecture Specification (`v1.0.0`)

## 1. System Overview & Data Flow

`syslens` is a **single, pure-Rust binary** separating kernel telemetry acquisition from auditing, semantic snapshot diffing, and multi-format rendering. It is scoped to on-demand inspection, auditing, snapshots, and exports—cleanly separated from **WatchDogX** (which owns real-time TUI monitoring and process killing).

```mermaid
flowchart TD
    subgraph Data Sources
        P["/proc filesystem<br/>(stat, meminfo, cpuinfo, uptime, mounts, net/*)"]
        S["/sys filesystem<br/>(block, class/{drm,hwmon,thermal,net,power_supply}, bus/{pci,usb}, dmi)"]
        E["/etc & EFI vars<br/>(os-release, sshd_config, ufw/nftables, efivars)"]
        V["Kernel libc calls<br/>(statvfs, uname, sysconf, localtime_r)"]
    end

    subgraph Collection Layer
        COL["src/collectors/*<br/>(&Path-injected parsers for synthetic unit testing)"]
    end

    subgraph Data Model
        MODEL["src/model.rs<br/>Strongly-typed SystemReport structs"]
    end

    subgraph Presentation, Audit & Snapshots
        TERM["src/render/terminal.rs<br/>(Unicode boxes, bars, NO_COLOR)"]
        AUDIT["src/audit.rs<br/>(doctor / audit rules & --strict)"]
        EXP["src/export/{json,markdown,html}.rs"]
        SNAP["src/snapshot.rs<br/>(0700 XDG store, path validation, semantic diff)"]
    end

    P --> COL
    S --> COL
    E --> COL
    V --> COL
    COL --> MODEL
    MODEL --> TERM
    MODEL --> AUDIT
    MODEL --> EXP
    MODEL --> SNAP
```

---

## 2. Repository & Crate Layout

```text
syslens/
├── Cargo.toml                 # Lean deps: clap, libc, serde, serde_json (+ cargo-deb metadata)
├── Cargo.lock                 # Tracked for deterministic builds
├── Makefile                   # build, test, check, install, uninstall, clean
├── install.sh                 # Prebuilt SHA256-verified installer (~/.local/bin, --deb, --uninstall)
├── packaging/                 # syslens.1 man page, build-deb.sh
├── .github/workflows/         # ci.yml + release.yml
├── tests/cli_integration.rs   # End-to-end CLI & snapshot integration tests
└── src/
    ├── main.rs                # clap CLI dispatch & exit code handling
    ├── lib.rs                 # Library crate root
    ├── cli.rs                 # Subcommands & global flags (--json, --markdown, --html, --no-color, --strict)
    ├── model.rs               # Strongly-typed SystemReport, AuditReport, and subsystem structs
    ├── sysfs.rs               # read_trimmed, read_u64/i64/u32, format_bytes, saturating math, TestRoot
    ├── collectors/            # os_kernel, dmi, virt, cpu, memory, gpu, displays, audio,
    │                          # storage, network, ports, battery, temps, fans, usb, pci, process, security
    ├── audit.rs               # Health thresholds & security posture checks
    ├── snapshot.rs            # Save, list, traversal-checked resolve, and semantic diff engine
    ├── export/                # json.rs, markdown.rs, html.rs (strict HTML escaping)
    └── render/                # terminal.rs (rounded box tables, color bars, NO_COLOR)
```

---

## 3. Collector Design & Performance

- **Minimal Dependencies:** Links only `libc`, `clap`, `serde`, and `serde_json`—avoiding `tokio`, `sysinfo`, and any Python runtime.
- **Overlapping CPU Sampling:** `collectors::collect_all` captures the opening `/proc/stat` sample before running other collectors and closes the 30ms sampling window at the end, keeping full-system collection around ~33ms in release builds.
- **Zero-Subprocess Core:** Storage (`statvfs`), PCI (`pci.ids`), USB, thermal/hwmon, DMI, `/proc/meminfo`, `/proc/net/route` default gateway, `/proc/net/{tcp,tcp6,udp,udp6}` listening sockets, and `/proc/[0-9]*` process summaries are all parsed natively in Rust.
- **Testable `&Path` Roots:** Every collector exposes `collect_from(...)` taking custom root paths so unit tests run deterministically against synthetic temp directories (`sysfs::test_util::TestRoot`).

---

## 4. Auditing, Exports & Snapshots

1. **Terminal Rendering (`src/render/terminal.rs`):** Rounded Unicode box tables (`╭─ ... ╮`), proportional usage bars, temperature color thresholds (Green `<60°C`, Yellow `60–79°C`, Red `>=80°C`), and automatic `NO_COLOR` / TTY / `--no-color` handling.
2. **Diagnostics & Security Audit (`src/audit.rs`):** Evaluates RAM/swap pressure, CPU 1m load vs logical cores, thermal zones and hwmon sensors, filesystem capacity and inode pressure, battery charge & health %, zombie processes, uptime, pending reboot, failed systemd units, ASLR, Yama `ptrace_scope`, kernel hardening sysctls, CPU hardware mitigations, AppArmor/SELinux/lockdown, Secure Boot, SSH posture, firewall state, and exposed wildcard-bound listening ports.
3. **Structured Exporters (`src/export/`):** Native `serde_json`, GitHub-Flavored Markdown tables (`minimal`, `full`, `doctor`/`audit`, `snapshot show`/`diff`), and dark responsive HTML5 with `html_escape()` against XSS.
4. **Snapshot Engine (`src/snapshot.rs`):** Writes `0600` JSON snapshots inside `0700` `$XDG_DATA_HOME/syslens/snapshots`, canonicalizes target paths to block directory traversal, supports `show`, two-file `diff`, `prune`, and computes identity-keyed semantic diffs (`Added`, `Removed`, `Changed`).
