use crate::{
    config::{Config, Cursor, expand},
    doctor, output, session,
};
use anyhow::{Context, Result};
use clap::Parser;
use rustix::fs::{FlockOperation, flock};
use std::{
    fs::File, os::unix::fs::OpenOptionsExt, path::PathBuf, process::ExitCode, sync::mpsc,
    time::Duration,
};

#[derive(Parser)]
#[command(
    version,
    about,
    after_help = "Drag to select a region or click a window. Esc/right-click cancels.\nExit codes: 0 success, 1 failure, 2 invalid arguments, 3 cancelled, 4 busy, 124 timeout."
)]
pub struct Args {
    /// Default: region. Use select to print only "x,y widthxheight" for other tools.
    #[arg(value_parser=["full","focused","active","region","area","window","annotate","select","smoke"])]
    mode: Option<String>,
    /// Select over the live desktop without capturing screen pixels (select only).
    #[arg(long)]
    live: bool,
    /// Accept only a dragged rectangle (select only).
    #[arg(long, conflicts_with = "window")]
    area: bool,
    /// Accept only a window click (select only).
    #[arg(long)]
    window: bool,
    /// Compatibility alias for -o FILE.
    #[arg(value_name = "FILE", conflicts_with = "file")]
    path: Option<PathBuf>,
    /// Write a new PNG file, or - for stdout. No implicit integrations.
    #[arg(short = 'o', long = "file", value_name = "FILE")]
    file: Option<PathBuf>,
    /// Capture one named monitor (full or smoke mode).
    #[arg(long, value_name = "MONITOR")]
    output: Option<String>,
    /// Load a Hyprlang file instead of ~/.config/hypr/freeze-shot.conf.
    #[arg(short, long, conflicts_with = "no_config")]
    config: Option<PathBuf>,
    /// Ignore configuration files and use built-in defaults plus CLI options.
    #[arg(long)]
    no_config: bool,
    /// Validate settings without connecting to a compositor.
    #[arg(long, conflicts_with_all=["print_config","doctor","mode"])]
    check_config: bool,
    /// Print settings after variable expansion and CLI overrides, without capturing.
    #[arg(long, conflicts_with_all=["doctor","mode"])]
    print_config: bool,
    /// Print the built-in Hyprlang example without reading user settings.
    #[arg(long, exclusive = true)]
    default_config: bool,
    /// List this user's Hyprland instances without capturing.
    #[arg(long, exclusive = true)]
    list_instances: bool,
    /// Select a Hyprland instance by index or full signature.
    #[arg(long, value_name = "ID|SIGNATURE")]
    instance: Option<String>,
    /// Check the session, outputs, protocols and optional integrations without capturing.
    #[arg(long)]
    doctor: bool,
    /// Copy PNG data without saving a file.
    #[arg(long,conflicts_with_all=["file","path","annotate","no_clipboard","clipboard"])]
    clipboard_only: bool,
    /// Copy the saved file even if disabled by default.
    #[arg(long, conflicts_with = "no_clipboard")]
    clipboard: bool,
    /// Skip automatic clipboard copying.
    #[arg(long)]
    no_clipboard: bool,
    /// Show a desktop notification for a saved file.
    #[arg(long, conflicts_with = "no_notify")]
    notify: bool,
    /// Skip desktop notifications.
    #[arg(long)]
    no_notify: bool,
    /// Open the saved PNG in the configured annotation program.
    #[arg(long)]
    annotate: bool,
    /// Cancel a stalled capture after 1–86400 seconds (default: 120).
    #[arg(long, value_name = "SECONDS")]
    timeout: Option<u64>,
    /// Logical pixels before a click becomes a drag (default: 3).
    #[arg(long)]
    drag_threshold: Option<i32>,
    /// Selection outline color (#RRGGBB).
    #[arg(long)]
    border_color: Option<String>,
    /// Outline width in logical pixels; 0 hides the border.
    #[arg(long)]
    border_width: Option<i32>,
    /// Color outside the selection (#RRGGBB).
    #[arg(long)]
    background_color: Option<String>,
    /// Opacity outside the selection (0–1).
    #[arg(long)]
    background_opacity: Option<f64>,
    /// Cursor during interactive selection, if supported.
    #[arg(long)]
    cursor: Option<Cursor>,
    /// Directory for automatically named files.
    #[arg(long,conflicts_with_all=["file","path","clipboard_only"])]
    directory: Option<PathBuf>,
    /// strftime basename (PNG extension added automatically).
    #[arg(long,conflicts_with_all=["file","path","clipboard_only"])]
    filename: Option<String>,
}
impl Args {
    fn configure(&self) -> Result<Config> {
        let mut cfg = if self.no_config {
            Config::defaults()?
        } else {
            Config::load(self.config.as_deref())?
        };
        macro_rules! apply {($section:ident:$($field:ident),+)=>{$(if let Some(v)=&self.$field {cfg.$section.$field=v.clone();})+}}
        apply!(general:timeout,drag_threshold);
        apply!(appearance:border_width,cursor);
        cfg.appearance.override_colors(
            self.border_color.as_deref(),
            self.background_color.as_deref(),
            self.background_opacity,
        )?;
        if self.clipboard || self.no_clipboard {
            cfg.clipboard.enabled = self.clipboard;
        }
        if self.notify || self.no_notify {
            cfg.notifications.enabled = self.notify;
        }
        apply!(output:filename);
        if self.directory.is_some() {
            cfg.output.directory.clone_from(&self.directory)
        }
        Ok(cfg)
    }
    fn usage_error(&self, msg: &str) -> ! {
        use clap::CommandFactory;
        Self::command()
            .error(clap::error::ErrorKind::ArgumentConflict, msg)
            .exit()
    }
    fn selection_mode<'a>(&self, mode: &'a str) -> &'a str {
        match mode {
            "select" if self.area => "area",
            "select" if self.window => "window",
            "annotate" => "region",
            _ => mode,
        }
    }
    fn plan(&self, cfg: &Config, mode: &str) -> Result<output::Plan> {
        if mode == "select" {
            if self.file.is_some()
                || self.path.is_some()
                || self.output.is_some()
                || self.directory.is_some()
                || self.filename.is_some()
                || self.clipboard_only
                || self.clipboard
                || self.notify
                || self.annotate
            {
                self.usage_error("select returns geometry only; remove screenshot output options")
            }
            return Ok(output::Plan {
                target: output::Target::Geometry,
                copy: false,
                notify: false,
                annotate: false,
            });
        }
        if self.live || self.area || self.window {
            self.usage_error("--live, --area and --window require select")
        }
        let file = self
            .file
            .as_ref()
            .or(self.path.as_ref())
            .map(|p| expand(p))
            .transpose()?;
        let stdout = file.as_deref() == Some(std::path::Path::new("-"));
        let annotate = self.annotate || mode == "annotate";
        if self.output.is_some() && !matches!(mode, "full" | "smoke") {
            self.usage_error("--output MONITOR requires full or smoke")
        }
        if mode == "smoke" && file.is_none() {
            self.usage_error("smoke requires an explicit output path")
        }
        if (stdout || self.clipboard_only) && (self.clipboard || self.notify || annotate) {
            self.usage_error(
                "stdout and --clipboard-only cannot be combined with file integrations",
            )
        }
        let implicit = file.is_none() && !matches!(mode, "focused" | "active" | "annotate");
        let copy = self.clipboard || (implicit && cfg.clipboard.enabled && !self.no_clipboard);
        let notify =
            self.notify || (implicit && cfg.notifications.enabled && !self.no_notify && !annotate);
        let target = if self.clipboard_only {
            output::Target::Clipboard
        } else if stdout {
            output::Target::Stdout
        } else {
            output::Target::File(file)
        };
        Ok(output::Plan {
            target,
            copy,
            notify,
            annotate,
        })
    }
}
fn lock(session: &session::Session) -> Result<Option<File>> {
    let f = File::options()
        .create(true)
        .truncate(false)
        .mode(0o600)
        .write(true)
        .open(session.dir().join("freeze-shot.lock"))
        .context("opening selection lock")?;
    match flock(&f, FlockOperation::NonBlockingLockExclusive) {
        Err(rustix::io::Errno::WOULDBLOCK) => Ok(None),
        Err(e) => Err(e.into()),
        Ok(()) => Ok(Some(f)),
    }
}
pub fn run() -> Result<ExitCode> {
    let args = Args::parse();
    if args.default_config {
        print!("{}", crate::config::DEFAULTS);
        return Ok(ExitCode::SUCCESS);
    }
    if args.list_instances {
        session::list()?;
        return Ok(ExitCode::SUCCESS);
    }
    let cfg = args.configure()?;
    let style = cfg.validate()?;
    if args.check_config {
        println!("Configuration OK");
        return Ok(ExitCode::SUCCESS);
    }
    if args.print_config {
        print!("{}", cfg.render()?);
        return Ok(ExitCode::SUCCESS);
    }
    if args.doctor {
        return doctor::run(&cfg, args.instance.as_deref());
    }
    let mode = args.mode.as_deref().unwrap_or("region");
    let mut plan = args.plan(&cfg, mode)?;
    let session = session::resolve(args.instance.as_deref())?;
    // The user's D-Bus notification service may belong to another desktop.
    if !session.current() && !args.notify {
        plan.notify = false;
    }
    let guard = if !matches!(mode, "full" | "focused" | "active") {
        let Some(f) = lock(&session)? else {
            eprintln!("freeze-shot: another selector is active");
            return Ok(4.into());
        };
        Some(f)
    } else {
        None
    };
    // Disconnecting also releases the Wayland grab and the advisory lock.
    let (tx, rx) = mpsc::channel::<()>();
    let timeout = cfg.general.timeout;
    std::thread::spawn(move || {
        if rx.recv_timeout(Duration::from_secs(timeout)) == Err(mpsc::RecvTimeoutError::Timeout) {
            eprintln!("freeze-shot: capture timed out");
            std::process::exit(124)
        }
    });
    let capture = crate::capture(
        &session,
        args.selection_mode(mode),
        args.live,
        args.output.as_deref(),
        style,
        cfg.general.drag_threshold,
    );
    drop(tx);
    drop(guard);
    let Some(frames) = capture? else {
        return Ok(3.into());
    };
    plan.deliver(&cfg, &session, frames)?;
    Ok(ExitCode::SUCCESS)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_never_uses_image_integrations() {
        for (flag, mode) in [
            ("--area", "area"),
            ("--window", "window"),
            ("--live", "select"),
        ] {
            let args = Args::try_parse_from(["freeze-shot", "select", flag]).unwrap();
            let plan = args.plan(&Config::defaults().unwrap(), "select").unwrap();
            assert_eq!(args.selection_mode("select"), mode);
            assert!(matches!(plan.target, output::Target::Geometry));
            assert!(!plan.copy && !plan.annotate && !plan.notify);
        }
    }
    #[test]
    fn precedence() {
        let a = Args::try_parse_from([
            "freeze-shot",
            "region",
            "--config",
            "freeze-shot.conf",
            "--border-width",
            "7",
            "--no-notify",
        ])
        .unwrap();
        let cfg = a.configure().unwrap();
        assert_eq!(cfg.validate().unwrap().width, 7);
        assert!(!a.plan(&cfg, "region").unwrap().notify);
    }
    #[test]
    fn incompatible_flags() {
        assert!(
            Args::try_parse_from(["freeze-shot", "full", "--clipboard-only", "-o", "-"]).is_err()
        );
    }
}
