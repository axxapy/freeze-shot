# freeze-shot — screenshot tool and region selector for Hyprland

[![AUR: freeze-shot](https://img.shields.io/aur/version/freeze-shot?logo=archlinux&label=AUR)](https://aur.archlinux.org/packages/freeze-shot) [![AUR: freeze-shot-bin](https://img.shields.io/aur/version/freeze-shot-bin?logo=archlinux&label=AUR%20bin)](https://aur.archlinux.org/packages/freeze-shot-bin)

![Clicking a window on the left monitor and dragging a region on the right](https://raw.githubusercontent.com/axxapy/freeze-shot/demo/assets/demo.gif)

Select a region or window from a frozen Hyprland desktop. Each monitor's preview and the saved PNG use the same captured pixels. Take your time with moving video, menus or transient notifications. No daemon or intermediate desktop image files.

Need coordinates instead of a PNG? Use [`freeze-shot select`](#standalone-selector) as a standalone selector for scripts, screen recorders and other tools that accept `slurp`-style geometry. Pick a region, window or monitor on a frozen or live desktop.

## Build and install

From [GitHub Releases](https://github.com/axxapy/freeze-shot/releases), download `freeze-shot-linux-x86_64.tar.gz` (Intel/AMD) or `freeze-shot-linux-aarch64.tar.gz` (ARM64) and its matching `.sha256` file. The portable builds use native Ubuntu 24.04 runners. They still need a compatible glibc and a running Hyprland session, but starting with 0.2 they include the Hyprlang parser, the required hyprutils code and the GNU C++ runtime. No matching system Hyprlang ABI is required. In the download directory:

```sh
package="freeze-shot-linux-$(uname -m)"
sha256sum -c "$package.tar.gz.sha256"
tar -xzf "$package.tar.gz"
install -Dm755 "$package/freeze-shot" "$HOME/.local/bin/freeze-shot"
"$HOME/.local/bin/freeze-shot" --doctor
```

To build from source, install a recent stable Rust toolchain, a C++23 compiler with `<print>` support, pkg-config and libhyprlang development files (≥0.5, tested with 0.6.8). On Arch the packages are `rust`, `gcc`, `pkgconf` and `hyprlang`. Run `cargo build --release --locked` and try `./target/release/freeze-shot --doctor` in your Hyprland session. To install locally, run `cargo install --path . --locked` and put Cargo's bin directory on `PATH`. No service or root privileges required.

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

Freeze-shot reads native Hyprlang from `$XDG_CONFIG_HOME/hypr/freeze-shot.conf` (normally `~/.config/hypr/freeze-shot.conf`) on every launch. No file, daemon or reload is required. The shipped [freeze-shot.conf](freeze-shot.conf) is also the built-in configuration. Omitted keys keep their defaults. Later assignments override earlier ones, and command-line flags take precedence.

```sh
freeze-shot --default-config                       # print the example
freeze-shot --check-config                         # validate without opening a display
freeze-shot --config ./theme.conf --check-config   # validate an alternate file
freeze-shot --print-config                         # inspect resolved settings
freeze-shot --no-config region                      # ignore user settings for one invocation
```

Define variables and settings directly in `freeze-shot.conf`:

```ini
$accent = rgb(89b4fa)

appearance {
    border_color = $accent
    border_width = 3
    background_color = rgba(11111b99)
}

selection {
    drag_threshold = 3
}
```

### Sharing settings with `source`

Like [hypr-share-picker](https://github.com/axxapy/hypr-share-picker), freeze-shot reads `source` files in place. For example, put `$accent = rgb(89b4fa)` in `~/.config/hypr/colors.conf` and use it in either application's configuration:

```ini
source = ./colors.conf

appearance {
    border_color = $accent
}
```

Relative paths resolve against the file containing the directive, including when you use `--config`. Absolute and `~/` paths work too. Use one regular file per top-level `source` line, not a glob. Later settings override earlier ones. To share a complete selection theme, put only settings both tools understand in `selection.conf` and add `source = ./selection.conf` after any defaults you want it to override.

Only include trusted files. Missing files, parse errors, recursive includes and nesting beyond 32 files (counting the main file) fail validation. Run `freeze-shot --check-config` to check the full chain or `--print-config` to see the resolved settings.

### Settings

- `general.timeout`: 1–86400 seconds. `selection.drag_threshold`: 1–128 logical pixels.
- `appearance`: `border_width` (0–128, 0 hides it), `border_color` and `background_color` (`rgb(RRGGBB)` or `rgba(RRGGBBAA)`), and `cursor` (`crosshair`, `default`, `pointer`). CLI colors still use `'#RRGGBB'`. `--background-opacity` (0–1) overrides the background alpha.
- `output`: optional `directory`, a `strftime` basename in `filename` and `format = png`. `--directory` and `--filename` override automatic file naming.
- `clipboard.enabled`, `notifications.enabled`, `notifications.thumbnail` and `notifications.annotation_action` accept `true` or `false`. Disable copying and thumbnails for sensitive content.

`clipboard.command` reads PNG on stdin. `annotation.command` takes `{file}` as a separate argument; optional `{output}` expands to the sibling `-annotated.png` path. Use quotes for arguments containing spaces. Arguments are split after Hyprlang variable expansion and passed directly to the program, not interpreted by a shell. A leading `~/` works in the executable path and output directory. Only load trusted files: commands can receive screenshot data, and `--print-config` can expose expanded values.

```ini
annotation {
    command = satty -f "{file}" -o "{output}"
}
```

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

| Package           | Release download             | Installation method                                               |
| ----------------- | ---------------------------- | ----------------------------------------------------------------- |
| `freeze-shot`     | `freeze-shot-aur.tar.gz`     | Compile and test from source with the system's shared libhyprlang. |
| `freeze-shot-bin` | `freeze-shot-bin-aur.tar.gz` | Install the verified portable binary without a Rust toolchain.      |

Install [freeze-shot](https://aur.archlinux.org/packages/freeze-shot) or [freeze-shot-bin](https://aur.archlinux.org/packages/freeze-shot-bin) from the AUR. Alternatively, extract the chosen recipe archive into an empty directory, inspect `PKGBUILD`, then run `makepkg -si` as a regular user. Both install `/usr/bin/freeze-shot`, so they cannot be installed together.

After a stable GitHub release uploads its assets, the **Update freeze-shot and freeze-shot-bin on AUR** job waits for approval in the `aur` environment. Review both recipes before approving. The job checks the latest release, tag commit, recipe digests and both existing AUR versions. Only the final step receives the dedicated `AUR_SSH_PRIVATE_KEY` environment secret. It uses hybrid ML-DSA-44 + Ed25519 authentication and a pinned AUR host key. Rerun only the failed job after a partial push: identical packages are skipped and changed same-version or older packages are refused. `bash .github/scripts/test-aur.sh` exercises these guards on Arch with local Git repositories and no credentials.

## License

Freeze-shot itself is [MIT-licensed](LICENSE). It uses hyprlang under LGPL-3.0-only. Portable binaries include library notices and instructions in [RELINK.md](packaging/portable/RELINK.md). Download `freeze-shot-relink.tar.gz` from the same release for the corresponding project, native libraries, vendored Rust dependencies and build instructions. This kit supports an offline rebuild with modified library sources.

## Development

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Ordinary Cargo builds and `cargo install` dynamically link system libhyprlang. To build the portable variant from a checkout on a native GNU/Linux host, install GCC 14 or newer with static `libstdc++` and `libgcc` archives. The first step explicitly downloads checksum-pinned upstream sources into `target/portable-deps` and refuses to overwrite existing source trees. Cargo's build script does not download them. Set `FREEZE_SHOT_DEPS_DIR` to use a different prepared directory.

```sh
bash packaging/portable/prepare.sh
cargo test --locked --features portable
cargo build --locked --release --features portable
bash packaging/portable/verify.sh portable target/release/freeze-shot
```

For a live test, `freeze-shot smoke -o test.png` briefly maps the overlay and crops the first 32×32 logical pixels on the first output. Use `--output NAME` to choose another display. Use a private directory and a new path. This does not test pointer input or clipboard behavior. Manually verify a moving background, drag in both directions, special workspaces, mixed scaling and cancellation before a release.
