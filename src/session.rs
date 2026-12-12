//! Resolve a Hyprland lock file once, then use the same identity for both sockets.
use anyhow::{Context, Result, bail, ensure};
use rustix::{net::sockopt::socket_peercred, process::getuid};
use std::{
    env, fs, io,
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::Command,
};
use wayland_client::Connection;

#[derive(Debug, Clone)]
pub struct Session {
    runtime: PathBuf,
    pub signature: String,
    pub display: String,
    pub pid: i32,
}

fn owned(path: &Path) -> io::Result<fs::Metadata> {
    let meta = path.symlink_metadata()?;
    if meta.uid() != getuid().as_raw() || meta.is_symlink() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(meta)
}
fn valid_name(name: &str) -> bool {
    !matches!(name, "" | "." | "..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
fn discover(runtime: &Path) -> Result<Vec<Session>> {
    ensure!(runtime.is_absolute(), "invalid user runtime directory");
    match owned(runtime) {
        Ok(meta) => ensure!(meta.is_dir(), "invalid user runtime directory"),
        // Headless hosts may have no runtime directory until graphical login.
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    }
    let base = runtime.join("hypr");
    match owned(&base) {
        Ok(meta) => ensure!(meta.is_dir(), "invalid Hyprland runtime directory"),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    }
    let mut sessions = vec![];
    for entry in fs::read_dir(&base)? {
        let entry = entry?;
        let Ok(signature) = entry.file_name().into_string() else {
            continue;
        };
        if !valid_name(&signature) || !owned(&entry.path()).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let lock = entry.path().join("hyprland.lock");
        if !owned(&lock).is_ok_and(|m| m.is_file() && m.len() <= 4096) {
            continue;
        }
        let Ok(text) = fs::read_to_string(lock) else {
            continue;
        };
        let mut lines = text.lines();
        let Some(pid) = lines
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .filter(|p| *p > 0)
        else {
            continue;
        };
        let Some(display) = lines.next().filter(|s| valid_name(s)) else {
            continue;
        };
        let session = Session {
            runtime: runtime.into(),
            signature,
            display: display.into(),
            pid,
        };
        if !owned(Path::new(&format!("/proc/{pid}"))).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        if [session.ipc_path(), session.display_path()]
            .iter()
            .all(|p| owned(p).is_ok_and(|m| m.file_type().is_socket()))
        {
            sessions.push(session);
        }
    }
    // Hyprland signatures end in _<start seconds>_<random>. Break ties deterministically.
    sessions.sort_by_key(|s| {
        (
            s.signature
                .rsplit('_')
                .nth(1)
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(u64::MAX),
            s.signature.clone(),
        )
    });
    Ok(sessions)
}
fn runtime() -> PathBuf {
    env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(format!("/run/user/{}", getuid().as_raw())))
}
fn table(sessions: &[Session]) -> String {
    use std::fmt::Write;
    let mut report = String::from("ID  WAYLAND          PID      CURRENT  SIGNATURE\n");
    for (id, s) in sessions.iter().enumerate() {
        let current = if s.current() { "*" } else { "-" };
        let _ = writeln!(
            report,
            "{id:<3} {:<16} {:<8} {current:<8} {}",
            s.display, s.pid, s.signature
        );
    }
    report
}
pub fn list() -> Result<()> {
    let sessions = discover(&runtime()).context("reading Hyprland instances")?;
    if sessions.is_empty() {
        println!("No running Hyprland instances for this user.")
    } else {
        print!("{}", table(&sessions))
    }
    Ok(())
}
fn choose(
    sessions: &[Session],
    selector: Option<&str>,
    inherited: Option<&str>,
    display: Option<&Path>,
) -> Result<Session> {
    if let Some(key) = selector {
        let found = if key.bytes().all(|b| b.is_ascii_digit()) {
            key.parse::<usize>().ok().and_then(|i| sessions.get(i))
        } else {
            sessions.iter().find(|s| s.signature == key)
        };
        return found.cloned().with_context(|| {
            format!("unknown or stale Hyprland instance {key:?}; run --list-instances")
        });
    }
    let Some(sig) = inherited.filter(|s| !s.is_empty()) else {
        let hint = if sessions.len() > 1 {
            format!("\n{}", table(sessions))
        } else {
            String::new()
        };
        bail!(
            "capture requires a Hyprland session; use --list-instances and --instance ID or run --doctor{hint}"
        )
    };
    let s = sessions
        .iter()
        .find(|s| s.signature == sig)
        .context("stale Hyprland session; run --list-instances and specify --instance")?;
    ensure!(
        s.matches_display(display),
        "WAYLAND_DISPLAY does not match the inherited Hyprland instance; select explicitly with --instance"
    );
    Ok(s.clone())
}
pub fn resolve(selector: Option<&str>) -> Result<Session> {
    let sessions = discover(&runtime()).context("reading Hyprland instances; run --doctor")?;
    choose(
        &sessions,
        selector,
        env::var("HYPRLAND_INSTANCE_SIGNATURE").ok().as_deref(),
        env::var_os("WAYLAND_DISPLAY").as_deref().map(Path::new),
    )
}
impl Session {
    pub fn dir(&self) -> PathBuf {
        self.runtime.join("hypr").join(&self.signature)
    }
    fn ipc_path(&self) -> PathBuf {
        self.dir().join(".socket.sock")
    }
    fn display_path(&self) -> PathBuf {
        self.runtime.join(&self.display)
    }
    fn matches_display(&self, display: Option<&Path>) -> bool {
        display.is_some_and(|p| p == Path::new(&self.display) || p == self.display_path())
    }
    pub fn current(&self) -> bool {
        env::var("HYPRLAND_INSTANCE_SIGNATURE").is_ok_and(|v| v == self.signature)
            && self.matches_display(env::var_os("WAYLAND_DISPLAY").as_deref().map(Path::new))
    }
    fn connect(&self, path: &Path) -> io::Result<UnixStream> {
        let socket = UnixStream::connect(path)?;
        let peer = socket_peercred(&socket)?;
        if peer.uid != getuid() || peer.pid.as_raw_nonzero().get() != self.pid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Hyprland socket owner or PID changed; recheck --list-instances",
            ));
        }
        Ok(socket)
    }
    pub fn ipc(&self) -> io::Result<UnixStream> {
        self.connect(&self.ipc_path())
    }
    pub fn wayland(&self) -> Result<Connection> {
        let stream = self
            .connect(&self.display_path())
            .with_context(|| format!("connecting to {}", self.display))?;
        Ok(Connection::from_socket(stream)?)
    }
    pub fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut cmd = Command::new(program);
        cmd.env("HYPRLAND_INSTANCE_SIGNATURE", &self.signature)
            .env("WAYLAND_DISPLAY", &self.display)
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .env_remove("WAYLAND_SOCKET");
        if !self.current() {
            cmd.env_remove("DISPLAY");
        }
        cmd
    }
}
