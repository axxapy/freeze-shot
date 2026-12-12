use std::process::Command;

pub fn isolated_cli() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_freeze-shot"));
    cmd.env_clear();
    // CI builds libhyprlang outside the system library directories.
    if let Some(path) = std::env::var_os("LD_LIBRARY_PATH") {
        cmd.env("LD_LIBRARY_PATH", path);
    }
    cmd
}
