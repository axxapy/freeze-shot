# freeze-shot — frozen screenshots for Hyprland

Select a region or window from a frozen Hyprland desktop. Each monitor's preview and the saved PNG use the same captured pixels. Take your time with moving video, menus or transient notifications. No daemon or intermediate desktop image files.

## Build and install

On Linux with a recent stable Rust toolchain, run `cargo build --release --locked` and try `./target/release/freeze-shot --doctor` in your Hyprland session. To install locally, run `cargo install --path . --locked` and put Cargo's bin directory on `PATH`. No service or root privileges required.

**Hyprland is the only supported compositor.** Even full-screen captures use Hyprland IPC to place monitors correctly. Window selection respects the visible special workspace on each monitor instead of offering windows underneath it. Run the tool from a Hyprland key binding or a terminal in that session. It needs `HYPRLAND_INSTANCE_SIGNATURE` and `XDG_RUNTIME_DIR` for IPC, plus Wayland shared memory, screencopy (`zwlr_screencopy_manager_v1`), layer-shell, viewporter, subcompositor, seat and `wl_output` v4. Cursor shape is optional. `--doctor` checks advertised capabilities, IPC and executable discovery without taking a screenshot. It cannot test compositor capture permissions or notification delivery.

Optional integrations: `wl-copy` from wl-clipboard, `notify-send` from libnotify with a running notification daemon, and Satty for annotations. No grim, slurp, jq, hyprctl or ImageMagick required. Use `-o` for file-only output with no external helpers.

## Usage

```sh
freeze-shot                         # drag a region or click a window
freeze-shot full                    # desktop including all monitors
freeze-shot full --output DP-2      # one named monitor
freeze-shot focused                 # focused monitor, file only
freeze-shot active                  # active window bounds, file only
freeze-shot area --clipboard-only   # drag only, no disk file
freeze-shot window -o capture.png   # click only, never overwrite
freeze-shot region -o - | satty -f -
freeze-shot region --annotate
freeze-shot region --border-color '#ff8800' --no-notify
freeze-shot --help
```

Escape or right-click cancels. The `annotate` mode is a shortcut for selecting a region and opening the saved file in the editor. A positional filename is also accepted. `-o FILE` / `--file FILE` is a destination; `--output NAME` selects a monitor for `full` or `smoke`. Explicit paths require an existing parent directory. `-o -` sends only PNG bytes to stdout; diagnostic messages go to stderr.

By default, unnamed captures go to `Screenshots` under the XDG Pictures directory, falling back to `~/Pictures/Screenshots`. Filenames use local time with a numeric suffix on collision. Files are created with private permissions. `region`, `window`, `area` and `full` also copy and notify by default. `--clipboard` and `--notify` explicitly enable these for a file; `--no-clipboard` and `--no-notify` disable them. A missing optional integration warns but does not discard a saved PNG. Clipboard-only and requested annotation failures return an error. Notification actions depend on the daemon and may keep the process alive until dismissal.

## Configuration

No configuration file is needed. Copy [config.example.toml](config.example.toml) to `$XDG_CONFIG_HOME/freeze-shot/config.toml` (normally `~/.config/freeze-shot/config.toml`) or use `--config PATH`. Built-in defaults are overridden first by TOML, then by CLI flags. Unknown keys are errors. Set `--directory` and `--filename` to customize automatic file naming. Only PNG is supported. The filename is a strftime basename, not a path. Colors use `#RRGGBB`; opacity is 0–1. Border width is 0–128 logical pixels, drag threshold 1–128, timeout 1–86400 seconds.

Commands are argument arrays, not shell expressions. Only use trusted configuration: it can run programs and give them screenshot data. The clipboard command reads PNG on stdin. The annotation command takes `{file}` as a separate argument; optional `{output}` expands to the sibling `-annotated.png` path. A leading `~/` works in the executable path and output directory. Screenshots may contain sensitive information; disable copying and notifications (or thumbnails alone) if appropriate.

Example Hyprland Lua bindings (use your compositor version's syntax):

```lua
hl.bind("Print", hl.dsp.exec_cmd("freeze-shot focused"))
hl.bind("ALT + Print", hl.dsp.exec_cmd("freeze-shot active"))
hl.bind("SHIFT + Print", hl.dsp.exec_cmd("freeze-shot region"))
```

## Behavior and limitations

Each output has a separate shared-memory frame, so monitors may freeze at slightly different instants. Layer-shell displays the captured buffers, with a double-buffered selection mask. Window picking uses visible workspace geometry, preferring the open special workspace on each monitor. It crops desktop pixels, not isolated window contents. Mixed-scale crops use the highest intersecting scale. Gaps are black. Only 8-bit RGB/BGR buffers with four bytes per pixel are supported. Monitor hotplug or incompatible geometry during a capture requires a retry.

Exit codes: 0 success, 1 runtime or configuration error, 2 CLI syntax error, 3 cancelled, 4 another selector holds the lock, 124 capture timeout. The lock is per user in `XDG_RUNTIME_DIR` and is released before encoding. `FREEZE_TRACE=1` prints timings on stderr; overlay submission is not physical display latency.

## License

[MIT](LICENSE).

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

For a live test, `freeze-shot smoke -o test.png` briefly maps the overlay and crops the first 32×32 logical pixels on the first output. Use `--output NAME` to choose another display. Use a private directory and a new path. This does not test pointer input or clipboard behavior. Manually verify a moving background, drag in both directions, special workspaces, mixed scaling and cancellation before a release.
