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

    let list_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "list", "--json"])
        .output()
        .expect("run snapshot list");
    assert!(list_out.status.success());
    let items: serde_json::Value =
        serde_json::from_slice(&list_out.stdout).expect("valid snapshot list JSON");
    assert_eq!(items.as_array().map(Vec::len), Some(1));

    let diff_out = Command::new(bin())
        .env("XDG_DATA_HOME", &temp_xdg)
        .args(["snapshot", "diff", "--json"])
        .output()
        .expect("run snapshot diff");
    assert!(diff_out.status.success());
    let diff_val: serde_json::Value =
        serde_json::from_slice(&diff_out.stdout).expect("valid diff JSON");
    assert!(diff_val.get("baseline").is_some());

    let _ = fs::remove_dir_all(&temp_xdg);
}
