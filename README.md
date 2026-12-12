# freeze-shot — screenshot tool and region selector for Hyprland

![Clicking a window on the left monitor and dragging a region on the right](https://raw.githubusercontent.com/axxapy/freeze-shot/demo/assets/demo.gif)

Select a region or window from a frozen Hyprland desktop. Each monitor's preview and the saved PNG use the same captured pixels. Take your time with moving video, menus or transient notifications. No daemon or intermediate desktop image files.

Need coordinates instead of a PNG? Use [`freeze-shot select`](#standalone-selector) as a standalone selector for scripts, screen recorders and other tools that accept `slurp`-style geometry. Pick a region, window or monitor on a frozen or live desktop.

## Build and install

From [GitHub Releases](https://github.com/axxapy/freeze-shot/releases), download `freeze-shot-linux-x86_64.tar.gz` (Intel/AMD) or `freeze-shot-linux-aarch64.tar.gz` (ARM64) and its matching `.sha256` file. Both binaries are built on native Ubuntu 24.04 runners and use glibc. In the download directory:

```sh
package="freeze-shot-linux-$(uname -m)"
sha256sum -c "$package.tar.gz.sha256"
tar -xzf "$package.tar.gz"
install -Dm755 "$package/freeze-shot" "$HOME/.local/bin/freeze-shot"
"$HOME/.local/bin/freeze-shot" --doctor
```

On Linux with a recent stable Rust toolchain, run `cargo build --release --locked` and try `./target/release/freeze-shot --doctor` in your Hyprland session. To install locally, run `cargo install --path . --locked` and put Cargo's bin directory on `PATH`. No service or root privileges required.

**Hyprland is the only supported compositor.** Even full-screen captures use Hyprland IPC to place monitors correctly. Window selection respects the visible special workspace on each monitor instead of offering windows underneath it. Run it inside that session or select an instance explicitly. It needs the current user's Hyprland IPC and Wayland sockets, Wayland shared memory, screencopy (`zwlr_screencopy_manager_v1`), layer-shell, viewporter, subcompositor, seat and `wl_output` v4. Cursor shape is optional. `--doctor` checks advertised capabilities, IPC and executable discovery without taking a screenshot. It cannot test compositor capture permissions or notification delivery.

Optional integrations: `wl-copy` from wl-clipboard, `notify-send` from libnotify with a running notification daemon, and Satty for annotations. No grim, slurp, jq, hyprctl or ImageMagick required. Use `-o` for file-only output with no external helpers.

## Usage

```sh
freeze-shot                         # drag a region or click a window to save a PNG
freeze-shot select                  # print geometry only, e.g. 120,350 1280x720
freeze-shot select --live           # select without freezing the desktop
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

## Standalone selector

`freeze-shot select` prints one line of global logical coordinates (`x,y widthxheight`, e.g. `-1280,40 720x480`) and exits. It never saves an image, copies to the clipboard, launches an editor or sends a notification. Drag to select a rectangle, click a window, or click empty space to select that monitor. `--area` restricts selection to drags and `--window` to windows. Escape or right-click cancels with status 3 and no stdout.

The default preview is frozen. Add `--live` to keep the desktop moving under the selection mask. Live selection does not request screencopy buffers; window hit boxes still reflect the layout when selection started. The overlay is removed before the geometry is printed. Screenshots and geometry selection share the same per-instance lock and appearance settings.

```sh
# Pass the rectangle to a separate recorder; cancel without starting it.
geometry=$(freeze-shot select --live) || exit $?
wf-recorder -g "$geometry" -f recording.mkv

# Other selection modes:
freeze-shot select --area
freeze-shot select --live --window
```

Selection can span monitors. For a single-output recorder such as `wf-recorder`, stay on one monitor or clip the result in the caller. Selecting a window returns a fixed rectangle; it does not track subsequent window movement. Video, audio and encoding are handled by the recorder, not freeze-shot.

## Multiple Hyprland instances and SSH

```sh
freeze-shot --list-instances
freeze-shot --doctor --instance 0
freeze-shot full --instance 0 -o desktop.png
freeze-shot region --instance 1 -o selection.png
# From inside a session, save its full signature for a later, explicit invocation:
freeze-shot focused --instance "$HYPRLAND_INSTANCE_SIGNATURE" -o focused.png
```

Run these commands on the machine hosting Hyprland, as the same user. `--list-instances` reads `hypr/*/hyprland.lock` under `$XDG_RUNTIME_DIR` (default `/run/user/<uid>`), without invoking `hyprctl`. It prints a zero-based ID, display, PID, current marker and full signature. IDs are assigned by start time, then signature; they can change as sessions start or stop. They are not logind session IDs. Use the **full signature** in automation to prevent accidentally selecting a different instance after a restart.

Without `--instance`, the inherited `HYPRLAND_INSTANCE_SIGNATURE` and `WAYLAND_DISPLAY` must match the same running instance. There is no automatic selection, even with just one instance. Explicit selection overrides inherited display and signature values. Both socket connections are checked against the user's UID and the compositor PID. A stale session fails rather than falling back to another display. Interactive selection happens on the selected desktop, not in the SSH terminal.

Clipboard and editor commands inherit the selected display, runtime directory and signature. Desktop notifications use a user-wide D-Bus service that may be on a different display, so automatic notifications are suppressed outside the inherited session. `--notify` opts back in. For noninteractive use, prefer `full -o FILE` or `full -o -` to avoid changing a clipboard or opening a window.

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

Exit codes: 0 success, 1 runtime or configuration error, 2 CLI syntax error, 3 cancelled, 4 another selector holds the lock, 124 capture timeout. The lock is per Hyprland instance in its runtime directory and is released before encoding. `FREEZE_TRACE=1` prints timings on stderr; overlay submission is not physical display latency.

## Releases and Arch Linux

Pushing a tag like `v1.2.3` creates a draft GitHub release with generated notes. Rerunning the workflow leaves existing drafts and releases unchanged. Review the notes and publish the draft in GitHub to start the Linux builds. Pushes and pull requests to `master` run checks only.

Each release includes two Arch package recipes alongside the Linux binaries and SHA-256 checksums. Choose **one** for x86-64 or ARM64:

| Package           | Release download             | Installation method                                             |
| ----------------- | ---------------------------- | --------------------------------------------------------------- |
| `freeze-shot`     | `freeze-shot-aur.tar.gz`     | Compile and test the source pinned to the release commit.        |
| `freeze-shot-bin` | `freeze-shot-bin-aur.tar.gz` | Verify and install the prebuilt binary. No Rust toolchain needed. |

Extract the chosen archive into an empty directory, inspect `PKGBUILD`, then run `makepkg -si` as a regular user. Both install `/usr/bin/freeze-shot`, so they cannot be installed together. Each archive includes `.SRCINFO` for AUR submission. The release workflow does not publish to the AUR.

## License

[MIT](LICENSE).

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

For a live test, `freeze-shot smoke -o test.png` briefly maps the overlay and crops the first 32×32 logical pixels on the first output. Use `--output NAME` to choose another display. Use a private directory and a new path. This does not test pointer input or clipboard behavior. Manually verify a moving background, drag in both directions, special workspaces, mixed scaling and cancellation before a release.
