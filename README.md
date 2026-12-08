# syslens

**Fast, Pure-Rust Linux Hardware, Security & Diagnostics Inspector (`v1.0.0`)**

`syslens` is a single-binary Linux inspection, unprivileged security auditing, drift snapshot, and reporting tool. It reads directly from `/proc`, `/sys`, and kernel `libc` interfaces—requiring zero Python runtime dependencies, zero `sudo` prompts, and zero external CLI tools for core telemetry.

> Designed as the on-demand inspection and auditing companion to **WatchDogX** (which owns real-time TUI monitoring and process control).

## Features

| Category | Details |
|---|---|
| **OS & Kernel** | `/etc/os-release`, `uname`, cmdline, loaded module count, uptime, boot time |
| **DMI / Firmware** | Machine, motherboard, BIOS/UEFI mode, devicetree fallback (unprivileged `/sys/devices/virtual/dmi/id`) |
| **Virtualization** | KVM/QEMU, VMware, VirtualBox, Xen, Hyper-V, Docker, Podman, Kubernetes, LXC |
| **CPU** | Model, vendor, physical/logical cores, cache, flags, per-core MHz, load average, usage % |
| **Memory** | RAM & swap totals, available, buffers, cache, shared, usage % |
| **GPU & Displays** | PCI display + DRM VRAM/driver, PCIe link speed/width, DRM connectors, EDID monitor name, backlight |
| **Storage** | Physical disks, partitions, mounts, `statvfs` capacity/usage |
| **Network & Ports** | Interfaces, MAC, operstate, speed/duplex, RX/TX counters, `/proc/net/route` gateway, `/proc/net/{tcp,tcp6,udp,udp6}` listening sockets |
| **Audio** | PCI audio controllers, `/proc/asound/*` cards/version, optional Pulse/PipeWire counts |
| **Power & Sensors** | Battery (`energy_*` & `charge_* * voltage_now` Wh, W), AC status, thermal zones, hwmon temps, fans |
| **USB & PCI** | USB topology & speed Mbps, PCI tree with `pci.ids` lookup & PCIe link info |
| **Processes** | State totals (running/sleeping/zombie/stopped) & top CPU/RSS consumers |
| **Security & Audit** | ASLR, Yama `ptrace_scope`, AppArmor/SELinux, Secure Boot, pending reboot, failed systemd units, SSH posture, firewall state |

### Diagnostics & Snapshots
- **`syslens doctor` / `syslens audit`** — Evaluates health thresholds and host security posture (`✓` / `⚠` / `✗`) with remediation hints, `--json`, and `--strict` (exits non-zero on critical findings).
- **`syslens snapshot save | list | diff [file]`** — Stores private (`0700`) JSON snapshots in `$XDG_DATA_HOME/syslens/snapshots` and performs pure-Rust semantic diffing (`Added`, `Removed`, `Changed`) across hardware, kernel, storage, listening ports, and security findings.

### Export Formats
- Terminal tables with rounded Unicode boxes, semantic color bars, `NO_COLOR` / `--no-color` support
- `--json` — Strongly-typed JSON report
- `--markdown` — GitHub-Flavored Markdown tables (`minimal` / `full`)
- `--html` — Self-contained dark responsive HTML5 report with strict XSS escaping

## Installation

### Prebuilt Binary (recommended, no root or Rust required)

```bash
curl -sfL https://raw.githubusercontent.com/kalchan12/syslens/main/install.sh | bash
```

Installs the static `musl` binary to `~/.local/bin/syslens` (verified via `SHA256SUMS.txt`).

#### Debian / Ubuntu (`.deb`) or Uninstall

```bash
curl -sfL https://raw.githubusercontent.com/kalchan12/syslens/main/install.sh | bash -s -- --deb
curl -sfL https://raw.githubusercontent.com/kalchan12/syslens/main/install.sh | bash -s -- --uninstall
```

### From Source

```bash
git clone https://github.com/kalchan12/syslens.git
cd syslens
make install
```

## Usage

```text
syslens                    Full system report (default)
syslens minimal            Concise single-screen overview
syslens full               All sections
syslens <section>          Single section (os, kernel, dmi, virt, cpu, memory, gpu,
                           displays, audio, storage, network, ports, battery,
                           temps, fans, usb, pci, processes, security)
syslens doctor             Health & security audit (alias: audit)
syslens audit --strict     Non-zero exit code on critical findings
syslens --json             JSON output (works with all subcommands)
syslens full --markdown    GitHub-Flavored Markdown report
syslens full --html        Self-contained dark HTML report
syslens snapshot save      Save a system snapshot
syslens snapshot list      List saved snapshots
syslens snapshot diff      Compare current state with latest snapshot
```

## Development & Verification

```bash
make test                  # cargo fmt --check, clippy -D warnings, cargo test, bash -n install.sh
./packaging/build-deb.sh   # Build .deb package into dist/ (requires cargo-deb)
```
