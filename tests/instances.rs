//! Simulate two compositors without connecting a test client to the user's desktop.
use std::{
    fs,
    os::unix::{fs::symlink, net::UnixListener},
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture {
    root: PathBuf,
    sockets: Vec<UnixListener>,
}
impl Fixture {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("fs-{}-{name}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir(root.join("hypr")).unwrap();
        Self {
            root,
            sockets: vec![],
        }
    }
    fn add(&mut self, sig: &str, display: &str) {
        let dir = self.root.join("hypr").join(sig);
        fs::create_dir(&dir).unwrap();
        fs::write(
            dir.join("hyprland.lock"),
            format!("{}\n{display}\n", std::process::id()),
        )
        .unwrap();
        self.sockets
            .push(UnixListener::bind(dir.join(".socket.sock")).unwrap());
        self.sockets
            .push(UnixListener::bind(self.root.join(display)).unwrap());
    }
    fn cli(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_freeze-shot"));
        cmd.env_clear()
            .env("HOME", &self.root)
            .env("XDG_RUNTIME_DIR", &self.root);
        cmd
    }
    fn run(&self, args: &[&str]) -> Output {
        self.cli().args(args).output().unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn list_is_ordered_and_skips_unusable_instances() {
    let mut f = Fixture::new("list");
    f.add("aaa_200_1", "wayland-2");
    f.add("zzz_100_3", "wayland-3");
    let dir = f.root.join("hypr/stale");
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("hyprland.lock"), "99999999\nwayland-3\n").unwrap();
    symlink(f.root.join("hypr/aaa_200_1"), f.root.join("hypr/link")).unwrap();
    let out = f
        .cli()
        .env("HYPRLAND_INSTANCE_SIGNATURE", "aaa_200_1")
        .env("WAYLAND_DISPLAY", "wayland-2")
        .arg("--list-instances")
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    let rows: Vec<_> = text.lines().collect();
    assert_eq!(rows.len(), 3);
    assert!(rows[1].starts_with('0') && rows[1].ends_with("zzz_100_3"));
    assert!(rows[2].contains('*') && rows[2].ends_with("aaa_200_1"));
}
#[test]
fn never_autoselect_or_retarget() {
    let mut f = Fixture::new("choose");
    f.add("abc_100_1", "wayland-1");
    let single = f.run(&["full", "-o", "-"]);
    assert!(!single.status.success());
    assert!(String::from_utf8_lossy(&single.stderr).contains("--instance"));
    f.add("xyz_200_2", "wayland-2");
    let many = f.run(&["full", "-o", "-"]);
    assert!(many.stdout.is_empty());
    let error = String::from_utf8_lossy(&many.stderr);
    assert!(error.contains("abc_100_1") && error.contains("xyz_200_2"));
    for sig in ["stale", "abc_100_1"] {
        let out = f
            .cli()
            .env("HYPRLAND_INSTANCE_SIGNATURE", sig)
            .env("WAYLAND_DISPLAY", "wayland-2")
            .arg("full")
            .output()
            .unwrap();
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("--instance"));
    }
    let out = f.run(&["--instance", "../bad", "full"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown or stale"));
}
#[test]
fn id_and_signature_select_the_same_lock() {
    use rustix::fs::{FlockOperation, flock};
    let mut f = Fixture::new("locked");
    f.add("abc_100_1", "wayland-1");
    f.add("xyz_200_2", "wayland-2");
    let lock = fs::File::create(f.root.join("hypr/xyz_200_2/freeze-shot.lock")).unwrap();
    flock(&lock, FlockOperation::LockExclusive).unwrap();
    for key in ["1", "xyz_200_2"] {
        let result = f
            .cli()
            .env("HYPRLAND_INSTANCE_SIGNATURE", "abc_100_1")
            .env("WAYLAND_DISPLAY", "wayland-1")
            .args(["region", "--instance", key])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(4));
    }
    assert!(!f.root.join("hypr/abc_100_1/freeze-shot.lock").exists());
}
