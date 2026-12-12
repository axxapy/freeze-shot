use anyhow::{Context, Result, ensure};
use chrono::format::{Item, StrftimeItems};
use serde::Deserialize;
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub general: General,
    pub appearance: Appearance,
    pub output: Output,
    pub clipboard: Clipboard,
    pub notifications: Notifications,
    pub annotation: Annotation,
}

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct General {
    pub timeout: u64,
    pub drag_threshold: i32,
}
impl Default for General {
    fn default() -> Self {
        Self {
            timeout: 120,
            drag_threshold: 3,
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Appearance {
    pub border_color: String,
    pub border_width: i32,
    pub background_color: String,
    pub background_opacity: f64,
    pub cursor: Cursor,
}
#[derive(Clone, Copy, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Cursor {
    Crosshair,
    Default,
    Pointer,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            border_color: "#89b4fa".into(),
            border_width: 3,
            background_color: "#11111b".into(),
            background_opacity: 0.6,
            cursor: Cursor::Crosshair,
        }
    }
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
impl Appearance {
    pub fn style(&self) -> Result<Style> {
        ensure!(
            (0..=128).contains(&self.border_width),
            "border-width must be 0..128"
        );
        ensure!(
            (0.0..=1.0).contains(&self.background_opacity),
            "background-opacity must be 0..1"
        );
        let bg = rgb(&self.background_color).context("background-color")?;
        let alpha = (self.background_opacity * 255.).round() as u32;
        // Wayland ARGB8888 stores premultiplied channels.
        let mut dim = alpha << 24;
        for shift in [0, 8, 16] {
            dim |= ((((bg >> shift) & 255u32) * alpha + 127) / 255) << shift;
        }
        Ok(Style {
            dim,
            border: 0xff000000 | rgb(&self.border_color).context("border-color")?,
            width: self.border_width,
            cursor: self.cursor,
        })
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    pub directory: Option<PathBuf>,
    pub filename: String,
    pub format: String,
}
impl Default for Output {
    fn default() -> Self {
        Self {
            directory: None,
            filename: "%Y-%m-%d %H-%M-%S".into(),
            format: "png".into(),
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Clipboard {
    pub enabled: bool,
    pub command: Vec<String>,
}
impl Default for Clipboard {
    fn default() -> Self {
        Self {
            enabled: true,
            command: vec!["wl-copy".into(), "--type".into(), "image/png".into()],
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "kebab-case")]
pub struct Notifications {
    pub enabled: bool,
    pub thumbnail: bool,
    pub annotation_action: bool,
}
impl Default for Notifications {
    fn default() -> Self {
        Self {
            enabled: true,
            thumbnail: true,
            annotation_action: true,
        }
    }
}
#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Annotation {
    pub command: Vec<String>,
}
impl Default for Annotation {
    fn default() -> Self {
        Self {
            command: ["satty", "-f", "{file}", "-o", "{output}"]
                .map(String::from)
                .into(),
        }
    }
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
        let path = match explicit {
            Some(p) => expand(p)?,
            None => config_dir()?.join("freeze-shot/config.toml"),
        };
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if explicit.is_none() && e.kind() == io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        toml::from_str(&text)
            .with_context(|| format!("invalid configuration in {}", path.display()))
    }
    pub fn validate(&self) -> Result<Style> {
        ensure!(
            (1..=86400).contains(&self.general.timeout),
            "timeout must be 1..86400 seconds"
        );
        ensure!(
            (1..=128).contains(&self.general.drag_threshold),
            "drag-threshold must be 1..128"
        );
        ensure!(self.output.format == "png", "only PNG output is supported");
        ensure!(
            !self.output.filename.is_empty()
                && !self.output.filename.contains(['/', '\0'])
                && !StrftimeItems::new(&self.output.filename).any(|i| matches!(i, Item::Error)),
            "filename must be a valid strftime basename"
        );
        for (name, command) in [
            ("clipboard", &self.clipboard.command),
            ("annotation", &self.annotation.command),
        ] {
            ensure!(
                command.first().is_some_and(|p| !p.trim().is_empty())
                    && !command.iter().any(|s| s.contains('\0')),
                "invalid {name}.command: expected a nonempty argument array"
            );
        }
        ensure!(
            self.annotation
                .command
                .iter()
                .skip(1)
                .any(|a| a == "{file}"),
            "annotation.command needs a separate {{file}} argument"
        );
        self.appearance.style()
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
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_config() {
        let c: Config =
            toml::from_str("[appearance]\nbackground-opacity=0.0\nborder-color='#010203'").unwrap();
        let s = c.validate().unwrap();
        assert_eq!((s.dim, s.border, s.width), (0, 0xff010203, 3));
    }
    #[test]
    fn invalid() {
        for txt in [
            "[appearance]\nborder-color='red'",
            "[general]\ntimeout=0",
            "[clipboard]\ncommand=[]",
            "[output]\nfilename='../x'",
            "[appearance]\nbackground-opacity=nan",
            "[output]\nfilename='%Q'",
        ] {
            assert!(toml::from_str::<Config>(txt).unwrap().validate().is_err());
        }
        assert!(toml::from_str::<Config>("[general]\ntimout=2").is_err());
    }
}
