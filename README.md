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
| **CPU** | Model, vendor, physical/logical cores, cache, flags, per-core MHz, min/max & governor, load average, usage % |
| **Memory** | RAM & swap totals, available, buffers, cache, shared, usage % |
| **GPU & Displays** | PCI display + DRM VRAM/driver, PCIe link speed/width, DRM connectors, EDID monitor name, backlight |
| **Storage** | Physical disks (SSD/NVMe/HDD, removable), natural-sorted partitions, mounts, `statvfs` capacity & inode usage |
| **Network & Ports** | Interfaces (kind, MTU, IPv4/IPv6 via `getifaddrs`, MAC, speed/duplex, RX/TX), DNS servers, `/proc/net/route` gateway, `/proc/net/{tcp,tcp6,udp,udp6}` sockets with `/etc/passwd` owner & service labels |
| **Audio** | PCI audio controllers, `/proc/asound/*` cards/version, optional Pulse/PipeWire counts |
| **Power & Sensors** | Battery (`energy_*` & `charge_* * voltage_now` Wh, W, health %, cycle count), AC status, thermal zones, driver-named hwmon temps, fans |
| **USB & PCI** | USB topology (`usb.ids` fallback, USB version, speed Mbps), PCI tree (`pci.ids`, kernel driver, PCIe link info) |
| **Processes** | State totals (running/sleeping/idle/zombie/stopped) & top CPU and RSS memory consumers |
| **Security & Audit** | ASLR, Yama `ptrace_scope`, kernel sysctls (`kptr_restrict`, `dmesg_restrict`, BPF, symlink/hardlink), AppArmor/SELinux/LSM stack, lockdown, CPU mitigations, Secure Boot, pending reboot, failed systemd units, SSH posture, firewall state |

### Diagnostics & Snapshots
- **`syslens doctor` / `syslens audit`** — Evaluates health thresholds, inodes, battery wear, and host security posture (`✓` / `⚠` / `✗`) with remediation hints, `--json`, `--markdown`, `--html`, and `--strict` (exits non-zero on critical findings).
- **`syslens snapshot save | list | show [file] | diff [file] [other] | prune [--keep N]`** — Stores private (`0700`) JSON snapshots in `$XDG_DATA_HOME/syslens/snapshots` and performs identity-keyed pure-Rust semantic diffing (`Added`, `Removed`, `Changed`) across hardware, kernel, storage, listening ports, and security findings.

### Export Formats
- Terminal tables with rounded Unicode boxes, semantic color bars, `NO_COLOR` / `--no-color` support
- `--json` — Strongly-typed JSON report (all commands)
- `--markdown` — GitHub-Flavored Markdown tables (`minimal`, `full`, `doctor`/`audit`, `snapshot show/diff`)
- `--html` — Self-contained dark responsive HTML5 report with strict XSS escaping (`minimal`, `full`, `doctor`/`audit`, `snapshot show/diff`)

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
syslens doctor --markdown  Markdown audit report (also supports --html, --json)
syslens --json             JSON output (works with all subcommands)
syslens full --markdown    GitHub-Flavored Markdown report
syslens full --html        Self-contained dark HTML report
syslens snapshot save      Save a system snapshot
syslens snapshot list      List saved snapshots
syslens snapshot show      Inspect a saved snapshot
syslens snapshot diff      Compare current state (or two snapshots) against baseline
syslens snapshot prune     Keep newest N snapshots (default: 10)
```

## Development & Verification

```bash
make test                  # cargo fmt --check, clippy -D warnings, cargo test, bash -n install.sh
./packaging/build-deb.sh   # Build .deb package into dist/ (requires cargo-deb)
```
