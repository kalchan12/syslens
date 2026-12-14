use std::fs;
use std::process::Command;

use syslens::model::SystemReport;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_syslens")
}

#[test]
fn test_cli_json_markdown_html_and_doctor_exports() {
    let out_json = Command::new(bin())
        .args(["minimal", "--json"])
        .output()
        .expect("run syslens minimal --json");
    assert!(out_json.status.success());
    let parsed: SystemReport =
        serde_json::from_slice(&out_json.stdout).expect("valid SystemReport JSON");
    assert!(!parsed.kernel.release.is_empty());

    let out_md = Command::new(bin())
        .args(["full", "--markdown"])
        .output()
        .expect("run syslens full --markdown");
    assert!(out_md.status.success());
    let md = String::from_utf8_lossy(&out_md.stdout);
    assert!(md.contains("# syslens System Report"));
    assert!(md.contains("## Security Posture"));

    let out_html = Command::new(bin())
        .args(["full", "--html"])
        .output()
        .expect("run syslens full --html");
    assert!(out_html.status.success());
    let html = String::from_utf8_lossy(&out_html.stdout);
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("</html>"));

    let out_doctor = Command::new(bin())
        .args(["audit", "--json"])
        .output()
        .expect("run syslens audit --json");
    assert!(out_doctor.status.success());
    let audit_val: serde_json::Value =
        serde_json::from_slice(&out_doctor.stdout).expect("valid AuditReport JSON");
    assert!(audit_val.get("findings").is_some());

    let out_doctor_md = Command::new(bin())
        .args(["doctor", "--markdown"])
        .output()
        .expect("run syslens doctor --markdown");
    assert!(out_doctor_md.status.success());
    assert!(String::from_utf8_lossy(&out_doctor_md.stdout)
        .contains("# syslens Health & Security Audit"));

    let out_min_md = Command::new(bin())
        .args(["minimal", "--markdown"])
        .output()
        .expect("run syslens minimal --markdown");
    assert!(out_min_md.status.success());
    assert!(String::from_utf8_lossy(&out_min_md.stdout).contains("# syslens System Overview"));
}

#[test]
fn test_cli_snapshot_save_list_diff_roundtrip() {
    let temp_xdg = std::env::temp_dir().join(format!("syslens_it_{}", std::process::id()));
    let _ = fs::remove_dir_all(&temp_xdg);
    fs::create_dir_all(&temp_xdg).expect("create temp xdg");

    let save_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "save", "--json"])
        .output()
        .expect("run snapshot save");
    assert!(save_out.status.success());

    let save_out2 = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "save", "--json"])
        .output()
        .expect("run second snapshot save");
    assert!(save_out2.status.success());

    let list_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "list", "--json"])
        .output()
        .expect("run snapshot list");
    assert!(list_out.status.success());
    let items: serde_json::Value =
        serde_json::from_slice(&list_out.stdout).expect("valid snapshot list JSON");
    let arr = items.as_array().expect("snapshot array");
    assert_eq!(arr.len(), 2);
    let first_name = arr[0]["name"].as_str().expect("first name");
    let second_name = arr[1]["name"].as_str().expect("second name");

    let show_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "show", first_name, "--json"])
        .output()
        .expect("run snapshot show");
    assert!(show_out.status.success());
    let shown: SystemReport =
        serde_json::from_slice(&show_out.stdout).expect("valid snapshot show JSON");
    assert!(!shown.kernel.release.is_empty());

    let diff_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "diff", first_name, second_name, "--markdown"])
        .output()
        .expect("run two-snapshot diff");
    assert!(diff_out.status.success());
    assert!(String::from_utf8_lossy(&diff_out.stdout).contains("# syslens Snapshot Diff"));

    let prune_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "prune", "--keep", "1", "--json"])
        .output()
        .expect("run snapshot prune");
    assert!(prune_out.status.success());
    let prune_val: serde_json::Value =
        serde_json::from_slice(&prune_out.stdout).expect("valid prune JSON");
    assert_eq!(prune_val["removed_count"].as_u64(), Some(1));

    let _ = fs::remove_dir_all(&temp_xdg);
}
