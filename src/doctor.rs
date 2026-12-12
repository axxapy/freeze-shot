use crate::{App, config::Config, hypr, output};
use anyhow::{Result, ensure};
use std::{env, process::ExitCode};
use wayland_client::{
    Connection,
    globals::{GlobalList, registry_queue_init},
};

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
pub fn check(globals: &GlobalList) -> Result<()> {
    for &(name, min) in REQUIRED {
        ensure!(
            supports(globals, name, min),
            "missing Wayland protocol {name} v{min}; run freeze-shot --doctor"
        )
    }
    Ok(())
}
pub fn run(cfg: &Config) -> Result<ExitCode> {
    println!(
        "freeze-shot {}\nConfiguration: valid\nSave directory: {}",
        env!("CARGO_PKG_VERSION"),
        cfg.directory()?.display()
    );
    let mut ok = true;
    for var in ["XDG_RUNTIME_DIR", "HYPRLAND_INSTANCE_SIGNATURE"] {
        let set = env::var_os(var).is_some_and(|v| !v.is_empty());
        ok &= set;
        println!("{var}: {}", if set { "set" } else { "missing" });
    }
    match Connection::connect_to_env() {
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
    match hypr::layout("region") {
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
