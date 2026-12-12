use crate::{
    Capture,
    config::{Config, expand},
    pixels,
};
use anyhow::{Context, Result, bail, ensure};
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    time::Instant,
};

use crate::session::Session;

pub enum Target {
    Geometry,
    File(Option<PathBuf>),
    Stdout,
    Clipboard,
}
pub struct Plan {
    pub target: Target,
    pub copy: bool,
    pub notify: bool,
    pub annotate: bool,
}

pub fn available(program: &str) -> bool {
    let Ok(p) = expand(Path::new(program)) else {
        return false;
    };
    let executable = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if p.components().count() > 1 {
        return executable(&p);
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|d| executable(&d.join(&p)))
}
fn new_file(path: &Path) -> io::Result<File> {
    File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}
fn reserve(dir: &Path, name: &str) -> Result<(PathBuf, File)> {
    ensure!(
        !name.contains(['/', '\0', '\n', '\r']) && !name.is_empty(),
        "invalid formatted filename"
    );
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let stem = name.strip_suffix(".png").unwrap_or(name);
    for n in 0..10000 {
        let file = if n == 0 {
            format!("{stem}.png")
        } else {
            format!("{stem}-{n}.png")
        };
        let path = dir.join(file);
        match new_file(&path) {
            Ok(f) => return Ok((path, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).with_context(|| format!("creating {}", path.display())),
        }
    }
    bail!("too many collisions for {name}")
}
fn clipboard(cfg: &Config, session: &Session, data: impl io::Read) -> Result<()> {
    let cmd = &cfg.clipboard.command;
    let mut child = session
        .command(expand(Path::new(&cmd[0]))?)
        .args(&cmd[1..])
        .stdin(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting {}", cmd[0]))?;
    let sent = {
        let mut input = child.stdin.take().context("opening clipboard pipe")?;
        let mut data = data;
        io::copy(&mut data, &mut input)
    };
    let status = child.wait()?;
    ensure!(status.success(), "{} exited with {status}", cmd[0]);
    sent?;
    Ok(())
}
fn annotate(cfg: &Config, session: &Session, path: &Path) -> Result<()> {
    let cmd = &cfg.annotation.command;
    let path = fs::canonicalize(path)?;
    let mut output = path.file_stem().context("missing filename")?.to_owned();
    output.push("-annotated.png");
    let mut child = session.command(expand(Path::new(&cmd[0]))?);
    for arg in &cmd[1..] {
        match arg.as_str() {
            "{file}" => child.arg(&path),
            "{output}" => child.arg(path.with_file_name(&output)),
            _ => child.arg(arg),
        };
    }
    let status = child
        .status()
        .with_context(|| format!("starting {}", cmd[0]))?;
    ensure!(status.success(), "{} exited with {status}", cmd[0]);
    Ok(())
}
fn notify(
    cfg: &Config,
    session: &Session,
    path: &Path,
    copied: bool,
    action: bool,
) -> Result<bool> {
    let mut cmd = session.command("notify-send");
    cmd.args(["-a", "freeze-shot", "-e"]);
    if cfg.notifications.thumbnail {
        cmd.arg("-i").arg(fs::canonicalize(path)?);
    }
    if action && cfg.notifications.annotation_action && available(&cfg.annotation.command[0]) {
        cmd.args(["-A", "default=Annotate"]);
    }
    let suffix = if copied {
        " · copied to clipboard"
    } else {
        ""
    };
    let reply = cmd
        .arg("Screenshot saved")
        .arg(format!("{}{suffix}", path.display()))
        .output()
        .context("starting notify-send")?;
    ensure!(
        reply.status.success(),
        "notify-send: {}",
        String::from_utf8_lossy(&reply.stderr).trim()
    );
    Ok(reply.stdout.trim_ascii() == b"default")
}
impl Plan {
    pub fn deliver(self, cfg: &Config, session: &Session, (sel, frames): Capture) -> Result<()> {
        let start = Instant::now();
        let (path, file) = match self.target {
            Target::Geometry => {
                writeln!(
                    io::stdout().lock(),
                    "{},{} {}x{}",
                    sel.x,
                    sel.y,
                    sel.w,
                    sel.h
                )?;
                return Ok(());
            }
            Target::Stdout => return pixels::write_png(io::stdout().lock(), sel, &frames),
            Target::Clipboard => {
                let mut png = Vec::new();
                pixels::write_png(&mut png, sel, &frames)?;
                drop(frames);
                return clipboard(cfg, session, &png[..]).context("clipboard-only capture failed");
            }
            Target::File(Some(path)) => {
                let f = new_file(&path).with_context(|| format!("creating {}", path.display()))?;
                (path, f)
            }
            Target::File(None) => reserve(
                &cfg.directory()?,
                &chrono::Local::now()
                    .format(&cfg.output.filename)
                    .to_string(),
            )?,
        };
        if let Err(e) = pixels::write_png(file, sel, &frames) {
            let _ = fs::remove_file(&path);
            return Err(e).context("encoding screenshot");
        }
        drop(frames);
        if env::var_os("FREEZE_TRACE").is_some() {
            eprintln!("saved {:?}", start.elapsed())
        }
        let copied = self.copy
            && match File::open(&path)
                .map_err(anyhow::Error::from)
                .and_then(|f| clipboard(cfg, session, f))
            {
                Ok(()) => true,
                Err(e) => {
                    eprintln!("freeze-shot: clipboard unavailable: {e:#}");
                    false
                }
            };
        let clicked = self.notify
            && notify(cfg, session, &path, copied, !self.annotate).unwrap_or_else(|e| {
                eprintln!("freeze-shot: notifications unavailable: {e:#}");
                false
            });
        if self.annotate || clicked {
            annotate(cfg, session, &path)
                .with_context(|| format!("saved {}, but annotation failed", path.display()))?
        }
        Ok(())
    }
}
#[test]
fn collision_safe() {
    let dir = env::temp_dir().join(format!("freeze-shot-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let (a, _) = reserve(&dir, "test.png").unwrap();
    let (b, _) = reserve(&dir, "test").unwrap();
    assert_ne!(a, b);
    assert!(reserve(&dir, "../escape").is_err());
    fs::remove_file(a).unwrap();
    fs::remove_file(b).unwrap();
    fs::remove_dir(dir).unwrap();
}
