# syslens — Security Specification & Threat Model

## 1. Security Architecture Principles

`syslens` is designed with the principle of **least privilege and zero system modification**:
1. **Read-Only Operation**: Neither the Bash script nor the Rust collector performs any write operations to kernel filesystems (`/proc`, `/sys`), system configurations, or services.
2. **Unprivileged by Default**: `syslens` runs as an ordinary unprivileged user. It does not require root privileges or `sudo` for standard hardware, network, and process metrics.
3. **Safe Fallbacks**: Commands requiring elevated privileges (such as `dmidecode` or `iptables`) fail gracefully without interactive password prompts hanging unattended pipelines.

---

## 2. Threat Model & Potential Attack Vectors

### Vector A: Command & Code Injection via Process / Kernel Strings
- **Context**: In multi-user systems or container environments, an unprivileged process or container might have arbitrary strings in its command line (`/proc/<pid>/cmdline`), hostname, process name (`comm`), or environment.
- **Risk**:
  - In `cmd_snapshot_diff`: Interpolating `$current_json` into a Python snippet via `'''$current_json'''` allows code injection if `$current_json` contains triple quotes and valid Python statements.
  - In `export_html`: Injecting unescaped HTML characters (`<script>`, `<img onerror=...>`) in process names or network interfaces could lead to Cross-Site Scripting (XSS) if the generated HTML report is rendered in a web browser.
- **Mitigation Requirement**:
  - Pass JSON payloads to Python strictly through `stdin` (`json.load(sys.stdin)`), never through inline string interpolation.
  - Apply standard HTML entity sanitization (`&`, `<`, `>`, `"`, `'`) to all dynamic variables rendered into the HTML exporter.

### Vector B: Arithmetic Overflow / Underflow Denial of Service
- **Context**:
  - In `syslens-collect/src/cpu.rs`: `(total_delta - idle_delta)` can underflow if `idle_delta > total_delta` due to non-atomic multi-core reading of `/proc/stat`.
  - In `syslens-collect/src/storage.rs`: Calculating block differences with mismatched types or inverted calculations.
- **Risk**: In debug builds, integer underflow panics and aborts execution. In release builds, wrapping produces ~`u64::MAX` values that corrupt statistics.
- **Mitigation Requirement**:
  - Always use checked or saturating arithmetic in Rust (e.g. `total_delta.saturating_sub(idle_delta)`).
  - Explicit bounds checking before division to prevent divide-by-zero panics.

### Vector C: Malicious File Descriptors & Symlink Traversal
- **Context**: `collect_system_load()` iterates through `/proc/[0-9]*/fd/*`.
- **Risk**:
  - Following untrusted symlinks in `/proc/<pid>/fd/` could block on named pipes (FIFOs), slow network sockets, or leak unprivileged file listings.
  - Unprivileged users scanning all `/proc` directories face thousands of permission denied warnings if not muted.
- **Mitigation Requirement**:
  - Suppress error output (`2>/dev/null`) and avoid resolving target link contents in file descriptor counting.
  - Prefer reading `/proc/sys/fs/file-nr` for system-wide allocated file descriptors instead of traversing per-process `fd` directories.

### Vector D: Local Snapshot Tampering & Path Traversal
- **Context**: `cmd_snapshot_save` and `cmd_snapshot_diff` read and write files under `$SNAPSHOT_DIR` (`~/.local/share/syslens/snapshots`).
- **Risk**: Passing malicious arguments (e.g. `../../etc/shadow`) to `syslens snapshot diff <file>`.
- **Mitigation Requirement**:
  - Validate that the snapshot target path resolves within canonical `$SNAPSHOT_DIR` or is a verified, readable file.
  - Ensure snapshot directory permissions are `0700` (private to current user).

---

## 3. Privilege & Capability Matrix

| Subsystem | Unprivileged Access | Root / Elevated Access | Fallback if Denied |
|---|---|---|---|
| **/proc, /sys** | Standard read access | Full access | Ignore unreadable entries |
| **DMI / SMBIOS** | Readable on modern kernels (`/sys/class/dmi/id`) | Full via `dmidecode` | Show "N/A" or "unknown" |
| **Process telemetry** | Can read own and visible world procs | Can read all process memory/cmdline | Ignores restricted procs |
| **Network Interfaces** | Reads `/sys/class/net` and `/proc/net/dev` | `ip link`, `ethtool` | Minimal MAC/state only |
| **Security Auditing** | Reads `/sys/kernel/security/`, Yama, ASLR | Full iptables rule inspect | Reports status or "N/A" |
| **Filesystems** | Reads `/proc/mounts`, calls `statvfs` | `lsblk`, `mount` details | Ignores unmounted/inaccessible mounts |
