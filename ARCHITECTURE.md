# syslens — Architecture Specification

## 1. System Overview & Data Flow

`syslens` implements a decoupled pipeline separating data acquisition from formatting and presentation.

```mermaid
flowchart TD
    subgraph Data Sources
        P["/proc filesystem<br/>(stat, meminfo, uptime, cpuinfo)"]
        S["/sys filesystem<br/>(devices, block, class, bus)"]
        V["Kernel libc calls<br/>(statvfs)"]
        U["Userland fallbacks<br/>(lspci, lsusb, lsblk, sensors)"]
    end

    subgraph Collection Layer
        RUST["syslens-rust (Native Collector)<br/>subcommands: all, cpu-usage, temps,<br/>fans, storage, usb, pci, processes"]
        BASH_COL["syslens (Bash Fallback Collectors)<br/>collect_cpu, collect_memory, collect_storage,<br/>collect_gpu, collect_battery, etc."]
    end

    subgraph In-Memory Data Store
        STORE["Associative Array: SYS<br/>Flat dotted keys e.g.<br/>cpu.model, storage.0.size, net.0.rx_bytes"]
    end

    subgraph Presentation & Export Layer
        TUI["Terminal Renderers<br/>(render_minimal, render_all, render_*)"]
        DOC["Doctor Engine<br/>(cmd_doctor: threshold health checks)"]
        WATCH["Live Watch Loop<br/>(cmd_watch)"]
        EXP["Export Engines<br/>(JSON, YAML, Markdown, HTML)"]
        SNAP["Snapshot Engine<br/>(save, list, diff)"]
    end

    P --> RUST
    S --> RUST
    V --> RUST

    P -.-> BASH_COL
    S -.-> BASH_COL
    U -.-> BASH_COL

    RUST -->|key=value stream stdout| STORE
    BASH_COL -->|store key value| STORE

    STORE --> TUI
    STORE --> DOC
    STORE --> WATCH
    STORE --> EXP
    STORE --> SNAP
```

---

## 2. In-Memory Store & The Collector Contract

The core architectural invariant is the **Data Store**:
- Implemented as a flat Bash associative array `declare -A SYS=()`.
- Access is abstracted through `store "$key" "$value"` and `get "$key"`.
- All keys follow a standardized dotted naming convention:
  - Primitive fields: `<subsystem>.<property>` (e.g., `os.pretty_name`, `cpu.logical`).
  - Indexed lists: `<subsystem>.<index>.<property>` (e.g., `storage.0.name`, `pci.1.slot`).
  - List sizes: `<subsystem>.count` (e.g., `storage.count`, `net.count`).

### Subprocess IPC Protocol
When `syslens` delegates collection to `syslens-rust`:
1. It executes `$rust_bin <subcommand>` (or `$rust_bin all`).
2. The binary writes directly to `stdout` in line-delimited key-value format:
   ```text
   cpu.usage_percent=12
   storage.0.name=sda
   storage.0.size=931.51G
   storage.count=1
   ```
3. Bash streams stdout using process substitution without temp files:
   ```bash
   while IFS='=' read -r key val; do
     [[ -n "$key" ]] && store "$key" "$val"
   done < <("$rust_bin" "$subcmd" 2>/dev/null)
   ```

---

## 3. Collector Layer Design

### Fast-Path Native Binary (`syslens-rust`)
Written in Rust with zero runtime dependencies beyond `libc`:
- **`all` Subcommand**: Single process spawn that sequentially gathers `storage`, `temps`, `fans`, `usb`, `pci`, and `process` in <25ms.
- **`cpu-usage`**: Reads `/proc/stat`, sleeps 30ms (compared to Bash's 300ms), reads `/proc/stat` again, computing delta usage with minimal latency.
- **`storage`**: Reads `/sys/block/*` for physical drives and partitions; matches mount points from `/proc/mounts`; calls `libc::statvfs` directly to obtain total, free, and available block statistics.
- **`temps` & `fans`**: Traverses `/sys/class/thermal/thermal_zone*` and `/sys/class/hwmon/hwmon*` sysfs trees.
- **`usb`**: Reads sysfs USB topology under `/sys/bus/usb/devices/` (retrieving vendor, product IDs, manufacturer, and device string).
- **`pci`**: Traverses `/sys/bus/pci/devices/`, parses PCI class and vendor/device IDs, and matches against system `pci.ids` databases.
- **`process`**: Scans `/proc/[0-9]*/stat`, `/proc/[0-9]*/status`, and `/proc/[0-9]*/cmdline` to compute state counts, memory RSS, and active CPU consumption without running `ps` or spawning subshells.

### Fallback Path (Pure Bash)
When `syslens-rust` is missing or fails:
- Direct reads from `/sys` and `/proc` using Bash builtins (`safe_read`, `safe_read_line`).
- When hardware access requires root (e.g. DMI tables), queries `dmidecode` via sudo only if available.
- Where kernel tables are not easily parsed, gracefully falls back to installed utilities (`ip`, `xrandr`, `sensors`, `lsblk`, `lspci`, `lsusb`, `ps`).

---

## 4. Rendering and Presentation Pipeline

1. **Terminal Rendering**:
   - ANSI color formatting enabled when stdout is a TTY and `NO_COLOR` is unset.
   - Unicode box-drawing characters for structured tabular sections.
   - Dynamic proportional usage bars (`usage_bar <percent> <color> <width>`).
   - Colorized thresholds for temperatures (Green <60°C, Yellow 60-79°C, Red >=80°C) and memory/disk utilization.

2. **Diagnostics Engine (`cmd_doctor`)**:
   - Compares system telemetry against operational thresholds:
     - Memory / Swap utilization >75% (warning), >90% (critical).
     - Per-core CPU load average exceeding core capacity.
     - Thermal limits above 60°C / 80°C.
     - Filesystem capacity >75% / >90%.
     - Battery health and low capacity alert (<20%).
     - Zombie processes count >0.
     - Security controls (ASLR disabled, Yama ptrace unrestricted).

3. **Structured Exporters**:
   - **JSON**: Python-driven dictionary reconstruction from dotted keys, with a pure-bash string escaping fallback.
   - **YAML**: Clean serialized format via PyYAML.
   - **Markdown**: Formatted GitHub-style tables and summary blocks.
   - **HTML**: Self-contained dark-themed responsive dashboard.
