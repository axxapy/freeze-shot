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
fn nested_sources_share_variables_and_preserve_order() {
    let f = Fixture::new("source");
    let theme = f.0.join("theme");
    fs::create_dir(&theme).unwrap();
    fs::write(theme.join("colors.conf"), "$accent = rgba(01020380)\n").unwrap();
    fs::write(
        theme.join("selection.conf"),
        "source = ./colors.conf\nappearance:border_width = 5\nselection:drag_threshold = 8\n",
    )
    .unwrap();
    f.write("appearance:border_width = 2\nsource = ~/theme/selection.conf\nappearance:border_color = $accent\nselection:drag_threshold = 6\n");
    let text = f.ok(&["--print-config"]);
    assert!(text.contains("border_color = rgba(01020380)"));
    assert!(text.contains("border_width = 5\n"));
    assert!(text.contains("drag_threshold = 6\n"));
    assert!(
        f.ok(&["--border-width", "7", "--print-config"])
            .contains("border_width = 7\n")
    );
}
#[test]
fn explicit_config_and_repeated_sources() {
    let f = Fixture::new("repeat");
    let part = f.0.join("part.conf");
    let main = f.0.join("main.conf");
    fs::write(&part, "appearance:border_width = 9\n").unwrap();
    fs::write(
        &main,
        format!(
            "source = {}\nappearance:border_width = 2\nsource = part.conf\n",
            part.display()
        ),
    )
    .unwrap();
    let text = f.ok(&["--config", main.to_str().unwrap(), "--print-config"]);
    assert!(text.contains("border_width = 9\n"));
}
#[test]
fn source_errors_fail_before_capture() {
    let f = Fixture::new("source-errors");
    let dir = f.0.join("xdg/hypr");
    fs::write(dir.join("bad.conf"), "appearance:unknown = 7\n").unwrap();
    fs::write(dir.join("loop.conf"), "source = alias.conf\n").unwrap();
    fs::write(dir.join("child.conf"), "source = deep-missing.conf\n").unwrap();
    std::os::unix::fs::symlink("freeze-shot.conf", dir.join("alias.conf")).unwrap();
    for (include, error) in [
        ("loop.conf", "recursive source"),
        ("bad.conf", "bad.conf"),
        ("missing.conf", "missing.conf"),
        ("child.conf", "deep-missing.conf"),
        (".", "not a regular file"),
        ("*.conf", "*.conf"),
    ] {
        f.write(&format!("source = {include}\n"));
        let out = f.run(&["--check-config"]);
        assert_eq!(out.status.code(), Some(1), "{include}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains(error), "{stderr}");
        f.ok(&["--no-config", "--check-config"]);
    }
}
#[test]
fn source_depth_counts_the_main_file() {
    let f = Fixture::new("depth");
    let dir = f.0.join("xdg/hypr");
    f.write("source = 1.conf\n");
    for i in 1..31 {
        fs::write(
            dir.join(format!("{i}.conf")),
            format!("source = {}.conf\n", i + 1),
        )
        .unwrap();
    }
    fs::write(dir.join("31.conf"), "appearance:border_width = 11\n").unwrap();
    assert!(f.ok(&["--print-config"]).contains("border_width = 11\n"));
    fs::write(dir.join("31.conf"), "source = 32.conf\n").unwrap();
    let out = f.run(&["--check-config"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("nesting limit"));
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
