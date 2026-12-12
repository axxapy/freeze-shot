use crate::{App, config::Config, hypr, output, session};
use anyhow::{Result, ensure};
use std::process::ExitCode;
use wayland_client::globals::{GlobalList, registry_queue_init};

const REQUIRED: &[(&str, u32)] = &[
    ("wl_compositor", 1),
    ("wl_subcompositor", 1),
    ("wl_shm", 1),
    ("wl_seat", 1),
    ("wl_output", 4),
    ("zwlr_screencopy_manager_v1", 1),
    ("zwlr_layer_shell_v1", 1),
    ("wp_viewporter", 1),
];
fn supports(globals: &GlobalList, name: &str, min: u32) -> bool {
    globals
        .contents()
        .with_list(|list| list.iter().any(|g| g.interface == name && g.version >= min))
}
pub fn check(globals: &GlobalList, live: bool) -> Result<()> {
    for &(name, min) in REQUIRED {
        if live && name == "zwlr_screencopy_manager_v1" {
            continue;
        }
        ensure!(
            supports(globals, name, min),
            "missing Wayland protocol {name} v{min}; run freeze-shot --doctor"
        )
    }
    Ok(())
}
pub fn run(cfg: &Config, selector: Option<&str>) -> Result<ExitCode> {
    println!(
        "freeze-shot {}\nConfiguration: valid\nSave directory: {}",
        env!("CARGO_PKG_VERSION"),
        cfg.directory()?.display()
    );
    let mut ok = true;
    let session = match session::resolve(selector) {
        Ok(s) => s,
        Err(e) => {
            println!("Session: {e:#}\nWayland: unavailable\nHyprland IPC: unavailable");
            return Ok(ExitCode::FAILURE);
        }
    };
    println!(
        "Instance: {} (PID {})\nWayland display: {}",
        session.signature, session.pid, session.display
    );
    match session.wayland() {
        Err(e) => {
            ok = false;
            println!("Wayland: unavailable ({e})")
        }
        Ok(conn) => match registry_queue_init::<App>(&conn) {
            Err(e) => {
                ok = false;
                println!("Wayland registry: {e}")
            }
            Ok((globals, _)) => {
                println!("Wayland protocols:");
                for &(name, min) in REQUIRED {
                    let found = supports(&globals, name, min);
                    ok &= found;
                    println!("  {name} v{min}: {}", if found { "ok" } else { "missing" })
                }
                println!(
                    "  wp_cursor_shape_manager_v1: {}",
                    if supports(&globals, "wp_cursor_shape_manager_v1", 1) {
                        "ok"
                    } else {
                        "optional, using compositor cursor"
                    }
                );
            }
        },
    }
    match hypr::layout(&session, "region") {
        Ok(layout) if !layout.monitors.is_empty() => {
            println!("Hyprland IPC: ok\nOutputs:");
            for m in layout.monitors {
                println!(
                    "  {}: {}x{}, scale {}, transform {}",
                    m["name"].as_str().unwrap_or("?"),
                    m["width"],
                    m["height"],
                    m["scale"],
                    m["transform"]
                );
            }
        }
        Ok(_) => {
            ok = false;
            println!("Hyprland: no active outputs")
        }
        Err(e) => {
            ok = false;
            println!("Hyprland IPC: unavailable ({e})")
        }
    }
    println!("Optional executables:");
    for name in [
        cfg.clipboard.command[0].as_str(),
        "notify-send",
        &cfg.annotation.command[0],
    ] {
        println!(
            "  {name}: {}",
            if output::available(name) {
                "found"
            } else {
                "not found"
            }
        );
    }
    if ok {
        println!("Prerequisites found (no capture performed).");
        Ok(ExitCode::SUCCESS)
    } else {
        println!("Run inside a supported Hyprland session.");
        Ok(ExitCode::FAILURE)
    }
}
