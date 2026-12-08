# syslens — AI Agent Operating Guide (`v1.0.0`)

## 1. Role and Mandate

This document serves as the operational guide and invariant handbook for AI agents working on the **syslens** repository.

`syslens` is a **single, pure-Rust Linux Hardware, Security & Diagnostics Inspector** (`v1.0.0`)—designed as the focused on-demand companion to **WatchDogX** (`watchdogx`).

---

## 2. Invariants & Rules of Engagement

1. **Clean Separation from WatchDogX**:
   - `syslens` owns **on-demand inspection, health/security auditing (`doctor` / `audit`), drift snapshots (`snapshot`), and portable reports** (Terminal, JSON, Markdown, HTML).
   - Do **not** add `watch` loops, Braille live graphs, or interactive TUI process killing; real-time monitoring belongs in **WatchDogX**.
2. **Lean Pure-Rust Dependencies**:
   - Keep `Cargo.toml` minimal (`clap`, `libc`, `serde`, `serde_json`).
   - Do **not** introduce heavy runtimes or wrapper crates (`tokio`, `sysinfo`, `regex`) or Python/Bash runtime dependencies.
3. **Resilient, Unprivileged Error Handling**:
   - Never use `.unwrap()` on external file I/O or system parsing; use `Option`, `Result`, and default fallbacks.
   - Never invoke interactive `sudo` prompts. Read `/sys/devices/virtual/dmi/id/*` and `/proc/*` unprivileged.
   - A failure in one collector must **never** abort remaining collectors in `collectors::collect_all`.
4. **No Side Effects on Target Systems**:
   - `syslens` is strictly a reader (aside from explicit `snapshot save` writes under `$XDG_DATA_HOME/syslens/snapshots` with `0700`/`0600` permissions). Never write to `/proc/sys`, alter network state, or kill processes.
5. **Safe Data Serialization & Path Handling**:
   - Pass all dynamic values through `export::html::html_escape()` in HTML output.
   - Canonicalize and validate snapshot paths against directory traversal.
6. **Cross-Distro Compatibility & Testability**:
   - Do not assume Debian-specific paths (`pci.ids` search paths, optional `systemd`).
   - Write sysfs/procfs parsers against injectable `&Path` roots with deterministic unit tests using `sysfs::test_util::TestRoot`.

---

## 3. Build & Test Commands (CI Gate)

`Cargo.lock` is tracked for deterministic builds. Run all of the following before committing:
```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
bash -n install.sh
```

Or simply:
```bash
make test
```

### Functional Verification
```bash
cargo run -- minimal
cargo run -- full
cargo run -- doctor
cargo run -- audit --json
cargo run -- full --markdown > /dev/null
cargo run -- full --html > /dev/null
```

---

## 4. Decision Flow for Changes

```mermaid
flowchart TD
    REQ[New Telemetry or Audit Requirement] --> SCOPE{Fits inspection, audit, snapshot, or export?}
    SCOPE -->|No - live TUI or process control| WATCHDOGX[Route to WatchDogX instead]
    SCOPE -->|Yes| SYSFS{Available in /proc, /sys, /etc, or libc?}
    SYSFS -->|Yes| RUST_IMPL[Implement in src/collectors/*.rs with &Path root]
    SYSFS -->|No| EXT_CHECK{Unprivileged non-blocking check?}
    EXT_CHECK -->|Yes| RUST_SAFE[Implement safely with graceful fallback]
    EXT_CHECK -->|No| REJECT[Skip or document as unsupported]

    RUST_IMPL --> TEST[Add TestRoot unit tests + run make test]
    RUST_SAFE --> TEST
    TEST --> RENDER[Update model.rs, audit.rs, snapshot.rs, exporters & terminal.rs]
```
