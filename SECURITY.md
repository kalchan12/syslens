# syslens — Security Specification & Threat Model (`v1.0.0`)

## 1. Security Architecture Principles

`syslens` is built on **least privilege, read-only kernel inspection, and zero untrusted code/command interpolation**:
1. **Read-Only Telemetry:** Collectors never write to `/proc`, `/sys`, or system configuration files. Only explicit `syslens snapshot save` writes user-owned JSON files under `$XDG_DATA_HOME/syslens/snapshots`.
2. **Unprivileged by Default:** Runs as a normal unprivileged user with zero `sudo` prompts (`dmidecode` is never invoked; DMI is read directly from `/sys/devices/virtual/dmi/id/*`).
3. **Zero Script Runtimes:** Eliminates the legacy Bash wrapper and embedded `python3` execution paths completely.

---

## 2. Mitigated Threat Vectors

### Vector A: Cross-Site Scripting (XSS) in HTML Export
- **Context:** Untrusted strings in `/proc/<pid>/cmdline`, hostnames, mount points, or hardware strings could contain `<script>`, `<img onerror=...>`, quotes, or `&`.
- **Mitigation:** `src/export/html.rs` routes every dynamic string through `html_escape()` (`&`, `<`, `>`, `"`, `'`), verified by unit tests against `<script>` and attribute-injection payloads.

### Vector B: Arithmetic Overflow / Underflow
- **Context:** Non-atomic `/proc/stat` counter snapshots or malformed `statvfs` / sysfs integers.
- **Mitigation:** `src/sysfs.rs`, `src/collectors/cpu.rs`, `src/collectors/memory.rs`, and `src/collectors/storage.rs` use `saturating_sub`, `saturating_mul`, `saturating_pct`, and `u128` intermediate math where appropriate, with unit tests covering counter underflow.

### Vector C: Malicious File Descriptors & Symlink Traversal
- **Context:** Reading `/proc` entries as an unprivileged user or resolving snapshot files.
- **Mitigation:** `syslens` never traverses `/proc/*/fd/*` symlinks. Snapshot paths in `src/snapshot.rs` are resolved via `fs::canonicalize()` and verified to reside inside the canonicalized snapshot directory (`0o700` dir, `0o600` files); relative/absolute traversal outside the directory is rejected and covered by unit tests.

### Vector D: Release Supply-Chain Integrity
- **Context:** End-user binary downloads via `install.sh`.
- **Mitigation:** `.github/workflows/release.yml` publishes `SHA256SUMS.txt` alongside release `.tar.gz` and `.deb` artifacts, and `install.sh` verifies the SHA-256 digest before installing.

---

## 3. Privilege & Capability Matrix

| Subsystem | Unprivileged Access | Root / Elevated Access | Fallback if Denied |
|---|---|---|---|
| **/proc, /sys** | Standard read access | Full access | Missing/restricted entries skipped gracefully |
| **DMI / SMBIOS** | Reads `/sys/devices/virtual/dmi/id/*` | Full access (e.g. `product_uuid`) | Field omitted cleanly (`None`) |
| **Process telemetry** | Visible `/proc/[0-9]*` entries | All processes | Skips unreadable PIDs |
| **Network & Ports** | Reads `/sys/class/net`, `/proc/net/{dev,route,tcp,tcp6,udp,udp6}` | Same | Empty/unknown fields |
| **Security Auditing** | Reads ASLR, Yama, AppArmor/SELinux, EFI SecureBoot, readable `sshd_config`, `ufw.conf` | Full `sshd_config` if mode `0600` | Reports readable subset or `not_detected` |
| **Filesystems** | Reads `/proc/mounts`, calls `libc::statvfs` | Same | Ignores inaccessible mounts |
