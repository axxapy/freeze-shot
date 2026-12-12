use anyhow::{Context, Result, bail, ensure};
use chrono::format::{Item, StrftimeItems};
use clap::ValueEnum;
use std::{
    env,
    ffi::{CStr, CString, c_char},
    fs,
    path::{Path, PathBuf},
};

pub const DEFAULTS: &str = include_str!("../freeze-shot.conf");

// Keep in sync with Settings in hyprlang.cpp. No C++ objects cross the boundary.
#[repr(C)]
struct Raw {
    timeout: i64,
    threshold: i64,
    border: i64,
    background: i64,
    width: i64,
    clipboard: i64,
    notifications: i64,
    thumbnail: i64,
    action: i64,
    cursor: [u8; 32],
    directory: [u8; 4096],
    filename: [u8; 4096],
    format: [u8; 32],
    copy_command: [u8; 4096],
    annotation_command: [u8; 4096],
}
unsafe extern "C" {
    fn freeze_shot_config(
        defaults: *const c_char,
        path: *const c_char,
        out: *mut Raw,
        size: usize,
        error: *mut c_char,
        capacity: usize,
    ) -> i32;
}

fn text(bytes: &[u8]) -> Result<&str> {
    Ok(CStr::from_bytes_until_nul(bytes)?.to_str()?)
}
fn flag(name: &str, value: i64) -> Result<bool> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => bail!("{name} must be true or false"),
    }
}
fn command(name: &str, bytes: &[u8]) -> Result<Vec<String>> {
    let words = shlex::split(text(bytes)?)
        .with_context(|| format!("unclosed quote or dangling escape in {name}.command"))?;
    ensure!(
        words.first().is_some_and(|p| !p.trim().is_empty()),
        "{name}.command must name an executable"
    );
    Ok(words)
}

pub struct Config {
    pub general: General,
    pub appearance: Appearance,
    pub output: Output,
    pub clipboard: Clipboard,
    pub notifications: Notifications,
    pub annotation: Annotation,
}
pub struct General {
    pub timeout: u64,
    pub drag_threshold: i32,
}
pub struct Appearance {
    pub border_color: u32,
    pub border_width: i32,
    pub background_color: u32,
    pub cursor: Cursor,
}
#[derive(Clone, Copy, ValueEnum)]
pub enum Cursor {
    Crosshair,
    Default,
    Pointer,
}
#[derive(Clone, Copy)]
pub struct Style {
    pub dim: u32,
    pub border: u32,
    pub width: i32,
    pub cursor: Cursor,
}
fn rgb(s: &str) -> Result<u32> {
    ensure!(
        s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit()),
        "expected #RRGGBB, got {s:?}"
    );
    Ok(u32::from_str_radix(&s[1..], 16)?)
}
// Hyprlang stores straight ARGB, but Wayland ARGB8888 uses premultiplied channels.
fn premultiply(color: u32) -> u32 {
    let alpha = color >> 24;
    let mut out = alpha << 24;
    for shift in [0, 8, 16] {
        out |= ((((color >> shift) & 255u32) * alpha + 127) / 255) << shift;
    }
    out
}
impl Appearance {
    pub fn override_colors(
        &mut self,
        border: Option<&str>,
        background: Option<&str>,
        opacity: Option<f64>,
    ) -> Result<()> {
        if let Some(v) = border {
            self.border_color = 0xff000000 | rgb(v).context("border-color")?;
        }
        if let Some(v) = background {
            self.background_color =
                (self.background_color & 0xff000000) | rgb(v).context("background-color")?;
        }
        if let Some(v) = opacity {
            ensure!((0.0..=1.0).contains(&v), "background-opacity must be 0..1");
            self.background_color =
                (self.background_color & 0xffffff) | (((v * 255.).round() as u32) << 24);
        }
        Ok(())
    }
}
pub struct Output {
    pub directory: Option<PathBuf>,
    pub filename: String,
    pub format: String,
}
pub struct Clipboard {
    pub enabled: bool,
    pub command: Vec<String>,
}
pub struct Notifications {
    pub enabled: bool,
    pub thumbnail: bool,
    pub annotation_action: bool,
}
pub struct Annotation {
    pub command: Vec<String>,
}

fn home() -> Result<PathBuf> {
    Ok(env::var_os("HOME").context("HOME is not set")?.into())
}
fn config_dir() -> Result<PathBuf> {
    match env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        Some(p) => Ok(p),
        None => Ok(home()?.join(".config")),
    }
}
pub fn expand(p: &Path) -> Result<PathBuf> {
    match p.strip_prefix("~") {
        Ok(rest) => Ok(home()?.join(rest)),
        Err(_) => Ok(p.into()),
    }
}
impl Config {
    pub fn load(explicit: Option<&Path>) -> Result<Self> {
        let path = if let Some(p) = explicit {
            expand(p)?
        } else {
            let path = config_dir()?.join("hypr/freeze-shot.conf");
            if !path.try_exists()? {
                return Self::defaults();
            }
            path
        };
        ensure!(
            path.is_file(),
            "configuration is not a file: {}",
            path.display()
        );
        Self::parse(&path).with_context(|| format!("invalid configuration in {}", path.display()))
    }
    pub fn defaults() -> Result<Self> {
        Self::parse(Path::new(""))
    }
    fn parse(path: &Path) -> Result<Self> {
        let path = CString::new(path.as_os_str().as_encoded_bytes())?;
        let defaults = CString::new(DEFAULTS)?;
        let mut raw = std::mem::MaybeUninit::<Raw>::zeroed();
        let mut error = [0u8; 4096];
        // SAFETY: input strings outlive this synchronous call. The C++ shim checks
        // the output size, copies bounded strings, and catches all exceptions.
        let raw = unsafe {
            if freeze_shot_config(
                defaults.as_ptr(),
                path.as_ptr(),
                raw.as_mut_ptr(),
                size_of::<Raw>(),
                error.as_mut_ptr().cast(),
                error.len(),
            ) != 0
            {
                bail!("{}", CStr::from_bytes_until_nul(&error)?.to_string_lossy());
            }
            raw.assume_init()
        };
        let directory = text(&raw.directory)?;
        let cfg = Self {
            general: General {
                timeout: raw.timeout.try_into().context("invalid timeout")?,
                drag_threshold: raw.threshold.try_into().context("invalid drag_threshold")?,
            },
            appearance: Appearance {
                border_color: raw.border.try_into().context("invalid border_color")?,
                background_color: raw
                    .background
                    .try_into()
                    .context("invalid background_color")?,
                border_width: raw.width.try_into().context("invalid border_width")?,
                cursor: Cursor::from_str(text(&raw.cursor)?, false)
                    .map_err(|_| anyhow::anyhow!("cursor must be crosshair, default or pointer"))?,
            },
            output: Output {
                directory: (!directory.is_empty()).then(|| directory.into()),
                filename: text(&raw.filename)?.into(),
                format: text(&raw.format)?.into(),
            },
            clipboard: Clipboard {
                enabled: flag("clipboard:enabled", raw.clipboard)?,
                command: command("clipboard", &raw.copy_command)?,
            },
            notifications: Notifications {
                enabled: flag("notifications:enabled", raw.notifications)?,
                thumbnail: flag("notifications:thumbnail", raw.thumbnail)?,
                annotation_action: flag("notifications:annotation_action", raw.action)?,
            },
            annotation: Annotation {
                command: command("annotation", &raw.annotation_command)?,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }
    pub fn validate(&self) -> Result<Style> {
        ensure!(
            (1..=86400).contains(&self.general.timeout),
            "timeout must be 1..86400 seconds"
        );
        ensure!(
            (1..=128).contains(&self.general.drag_threshold),
            "drag_threshold must be 1..128"
        );
        ensure!(
            (0..=128).contains(&self.appearance.border_width),
            "border_width must be 0..128"
        );
        ensure!(self.output.format == "png", "only PNG output is supported");
        ensure!(
            !self.output.filename.is_empty()
                && !self.output.filename.contains(['/', '\0'])
                && !StrftimeItems::new(&self.output.filename).any(|i| matches!(i, Item::Error)),
            "filename must be a valid strftime basename"
        );
        ensure!(
            self.annotation
                .command
                .iter()
                .skip(1)
                .any(|a| a == "{file}"),
            "annotation.command needs a separate {{file}} argument"
        );
        Ok(Style {
            dim: premultiply(self.appearance.background_color),
            border: premultiply(self.appearance.border_color),
            width: self.appearance.border_width,
            cursor: self.appearance.cursor,
        })
    }
    pub fn directory(&self) -> Result<PathBuf> {
        if let Some(p) = &self.output.directory {
            return expand(p);
        }
        if let Ok(text) = fs::read_to_string(config_dir()?.join("user-dirs.dirs")) {
            for line in text.lines() {
                if let Some(v) = line
                    .trim()
                    .strip_prefix("XDG_PICTURES_DIR=\"")
                    .and_then(|v| v.strip_suffix('"'))
                {
                    if let Some(rest) = v.strip_prefix("$HOME/") {
                        return Ok(home()?.join(rest).join("Screenshots"));
                    }
                    if Path::new(v).is_absolute() {
                        return Ok(Path::new(v).join("Screenshots"));
                    }
                }
            }
        }
        Ok(home()?.join("Pictures/Screenshots"))
    }
    pub fn render(&self) -> Result<String> {
        let appearance = &self.appearance;
        let cursor = appearance
            .cursor
            .to_possible_value()
            .context("invalid cursor")?;
        let directory = self
            .output
            .directory
            .as_ref()
            .map(|p| format!("    directory = {}\n", p.display()))
            .unwrap_or_default();
        let quote = |cmd: &[String]| shlex::try_join(cmd.iter().map(String::as_str));
        let out = format!(
            r#"general {{
    timeout = {timeout}
}}

appearance {{
    border_color = rgba({border:08x})
    border_width = {width}
    background_color = rgba({background:08x})
    cursor = {cursor}
}}

selection {{
    drag_threshold = {threshold}
}}

output {{
{directory}    filename = {filename}
    format = {format}
}}

clipboard {{
    enabled = {copy}
    command = {copy_command}
}}

notifications {{
    enabled = {notify}
    thumbnail = {thumbnail}
    annotation_action = {action}
}}

annotation {{
    command = {editor}
}}
"#,
            timeout = self.general.timeout,
            border = appearance.border_color.rotate_left(8),
            width = appearance.border_width,
            background = appearance.background_color.rotate_left(8),
            cursor = cursor.get_name(),
            threshold = self.general.drag_threshold,
            filename = self.output.filename,
            format = self.output.format,
            copy = self.clipboard.enabled,
            copy_command = quote(&self.clipboard.command)?,
            notify = self.notifications.enabled,
            thumbnail = self.notifications.thumbnail,
            action = self.notifications.annotation_action,
            editor = quote(&self.annotation.command)?,
        );
        Ok(out.replace('#', "##"))
    }
}
