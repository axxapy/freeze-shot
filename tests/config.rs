mod common;
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Fixture(PathBuf);
impl Fixture {
    fn new(id: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("freeze-shot-config-{}-{id}", std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("xdg/hypr")).unwrap();
        Self(root)
    }
    fn cli(&self) -> Command {
        let mut cmd = common::isolated_cli();
        cmd.env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("xdg"));
        cmd
    }
    fn write(&self, s: &str) {
        fs::write(self.0.join("xdg/hypr/freeze-shot.conf"), s).unwrap()
    }
    fn run(&self, args: &[&str]) -> Output {
        self.cli().args(args).output().unwrap()
    }
    fn ok(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn shipped_example_matches_defaults_without_a_desktop() {
    let f = Fixture::new("defaults");
    let defaults = f.ok(&["--default-config"]);
    assert_eq!(defaults, include_str!("../freeze-shot.conf"));
    let expected = f.ok(&["--print-config"]);
    assert!(expected.contains("background_color = rgba(11111b99)"));
    assert!(expected.contains("drag_threshold = 3"));
    assert!(!expected.contains("directory ="));
    f.write(&defaults);
    assert_eq!(expected, f.ok(&["--print-config"]));
    f.write(&expected);
    assert_eq!(expected, f.ok(&["--print-config"]));
}
#[test]
fn native_variables_and_cli_precedence() {
    let f = Fixture::new("theme");
    f.write(
        r#"$accent = rgba(01020380)
appearance {
    border_color = $accent
    border_width = 5
}
selection:drag_threshold = 9
annotation:command = '/opt/editor with spaces' -f "{file}"
"#,
    );
    let text = f.ok(&[
        "--print-config",
        "--border-width",
        "7",
        "--background-opacity",
        "0.5",
        "--no-notify",
    ]);
    for expected in [
        "border_color = rgba(01020380)",
        "border_width = 7",
        "background_color = rgba(11111b80)",
        "drag_threshold = 9",
        "editor with spaces",
        "enabled = false",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    f.write(&text);
    assert_eq!(text, f.ok(&["--print-config"]));
}
#[test]
fn source_does_not_load_another_file() {
    let f = Fixture::new("source");
    fs::write(
        f.0.join("xdg/hypr/colors.conf"),
        "appearance:border_width = 5\n",
    )
    .unwrap();
    let file = f.0.join("xdg/hypr/colors.conf");
    f.write(&format!(
        "appearance:border_width = 2\nsource = {}\n",
        file.display()
    ));
    // libhyprlang 0.6.8 ignores unknown top-level directives. Other versions
    // may reject them. Neither should apply the referenced settings.
    let out = f.run(&["--print-config"]);
    if out.status.success() {
        assert!(String::from_utf8_lossy(&out.stdout).contains("border_width = 2\n"));
    } else {
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("source"));
    }
}
#[test]
fn rejects_invalid_settings() {
    let f = Fixture::new("invalid");
    for s in [
        "general:missing = 1",
        "general:timeout = 0",
        "appearance:border_width = 129",
        "appearance:cursor = bad",
        "selection:drag_threshold = -1",
        "notifications:thumbnail = 2",
        "clipboard:command = 'oops",
        "annotation:command = satty",
        "output:filename = ../test",
        "output:filename = %Q",
        "output:format = jpeg",
    ] {
        f.write(s);
        let out = f.run(&["--check-config"]);
        assert_eq!(out.status.code(), Some(1), "{s}");
        assert!(out.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("freeze-shot.conf"),
            "{s}"
        );
    }
    f.ok(&["--no-config", "--check-config"]);
    f.ok(&["--config", "freeze-shot.conf", "--check-config"]);
}
#[test]
fn explicit_config_is_parsed_as_hyprlang_regardless_of_extension() {
    let f = Fixture::new("explicit");
    let path = f.0.join("settings");
    fs::write(&path, "appearance:border_width = 9\n").unwrap();
    let text = f.ok(&["--config", path.to_str().unwrap(), "--print-config"]);
    assert!(text.contains("border_width = 9\n"));
}
