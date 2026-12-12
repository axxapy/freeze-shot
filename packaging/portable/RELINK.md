# Portable freeze-shot: notices and relinking

The freeze-shot application and its C++ bridge are MIT-licensed. **This portable executable uses hyprlang 0.6.8, Copyright (C) 2023–2024 Hypr Development, under the GNU Lesser General Public License version 3 only. The library and its use are covered by that license.** See `licenses/LGPL-3.0.txt`, `licenses/GPL-3.0.txt` and `licenses/hyprlang-COPYRIGHT`. The upstream source archive's `COPYRIGHT` and `LICENSE` govern the bundled library, not any distribution's package metadata.

The executable also includes unmodified string utilities from hyprutils 0.14.5 (BSD-3-Clause), GNU C++ and GCC runtime code (GPLv3 with GCC Runtime Library Exception 3.1), and Rust dependencies under their respective licenses. See `licenses/` for notices. The build selects original source files in `build.rs` rather than modifying the libraries or their CMake projects. It does not link Pixman. glibc and the ELF loader are provided by the host.

## Rebuild with a modified library

Download `freeze-shot-relink.tar.gz` from the **same [GitHub release](https://github.com/axxapy/freeze-shot/releases)** as the binary, at no additional charge. It contains the application source, lockfile, vendored Rust crates, complete Hyprland library sources and build scripts for both architectures. No freeze-shot license terms restrict modifying these libraries, relinking the application, or reverse engineering it to debug such modifications.

Use a Linux GNU host matching the desired architecture with a recent stable Rust toolchain, GNU C++ with C++23 `<print>` support (GCC 14 or later), binutils, GNU static runtime archives and standard build tools. The source bundle needs neither a system Hyprlang installation nor network access to build.

```sh
tar -xzf freeze-shot-relink.tar.gz
cd freeze-shot-relink
# Make your changes in native/hyprlang or native/hyprutils first.
export FREEZE_SHOT_DEPS_DIR="$PWD/native"
cargo build --frozen --release --features portable
./target/release/freeze-shot --config freeze-shot.conf --check-config
```

To use your build without replacing the packaged executable, run it by absolute path or install it with `install -Dm755 target/release/freeze-shot ~/.local/bin/freeze-shot` and put `~/.local/bin` first in `PATH`. If your modifications introduce new translation units or dependencies, add those to `build.rs`. Do not run `prepare.sh` over modified sources.
