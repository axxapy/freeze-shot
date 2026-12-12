use std::process::Command;

fn cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_freeze-shot"));
    cmd.env_clear()
        .env("HOME", "/nonexistent")
        .env("XDG_RUNTIME_DIR", "/nonexistent/freeze-shot-runtime");
    cmd
}

#[test]
fn help_and_version_work_without_a_session() {
    for arg in ["--help", "--version"] {
        let out = cli().arg(arg).output().unwrap();
        assert!(out.status.success());
        assert!(String::from_utf8_lossy(&out.stdout).contains("freeze-shot"));
    }
}

#[test]
fn missing_runtime_directory_means_no_instances() {
    let out = cli().arg("--list-instances").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("No running Hyprland instances"));
}

#[test]
fn offline_doctor_reports_missing_session() {
    let out = cli().arg("--doctor").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let report = String::from_utf8_lossy(&out.stdout);
    assert!(report.contains("Wayland: unavailable"));
    assert!(report.contains("Hyprland IPC: unavailable"));
}

#[test]
fn capture_requires_hyprland_before_connecting_to_wayland() {
    for mode in ["full", "region"] {
        let out = cli().args([mode, "-o", "-"]).output().unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains("requires a Hyprland session"));
        assert!(error.contains("--doctor"));
    }
}

#[test]
fn invalid_requests_do_not_capture() {
    for (args, code) in [
        (vec!["region", "--output", "DP-1"], 2),
        (vec!["region", "--live"], 2),
        (vec!["full", "--area"], 2),
        (vec!["select", "--area", "--window"], 2),
        (vec!["select", "--live", "-o", "-"], 2),
        (vec!["select", "out.png"], 2),
        (vec!["select", "--clipboard-only"], 2),
        (vec!["select", "--annotate"], 2),
        (vec!["select", "--notify"], 2),
        (vec!["full", "-o", "-", "--annotate"], 2),
        (vec!["full", "--config", "/nonexistent/config.toml"], 1),
        (vec!["full", "--background-opacity", "2"], 1),
        (vec!["full", "-o", "-"], 1),
    ] {
        let out = cli().args(args).output().unwrap();
        assert_eq!(out.status.code(), Some(code));
        assert!(out.stdout.is_empty());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("panicked"));
    }
}
