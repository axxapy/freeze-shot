#!/usr/bin/env bash
# Run from the repository root after cargo build --release --features portable.
set -euo pipefail
export LC_ALL=C
arch=$(uname -m)
case $arch in
    x86_64|aarch64) ;;
    *) echo "Unsupported release architecture: $arch" >&2; exit 1 ;;
esac
package=freeze-shot-linux-$arch
deps=${FREEZE_SHOT_DEPS_DIR:-target/portable-deps}
bin=${CARGO_TARGET_DIR:-target}/release/freeze-shot
dest=dist/$package
bash packaging/portable/verify.sh portable "$bin"
mkdir -p dist
mkdir "$dest"
install -m755 "$bin" "$dest/"
install -m644 README.md LICENSE freeze-shot.conf packaging/portable/RELINK.md "$dest/"
mkdir "$dest/licenses"
install -m644 packaging/portable/licenses/*.txt "$dest/licenses/"
install -m644 "$deps/hyprlang/LICENSE" "$dest/licenses/LGPL-3.0.txt"
install -m644 "$deps/hyprlang/COPYRIGHT" "$dest/licenses/hyprlang-COPYRIGHT"
install -m644 "$deps/hyprutils/LICENSE" "$dest/licenses/hyprutils-BSD-3-Clause.txt"

# Include crate notices in each binary archive, not just the relink bundle.
cargo metadata --frozen --features portable --format-version 1 --filter-platform "$arch-unknown-linux-gnu" |
    python3 -c '
import json, pathlib, shutil, sys
for pkg in json.load(sys.stdin)["packages"]:
    if not pkg["source"]:
        continue
    root = pathlib.Path(pkg["manifest_path"]).parent
    dest = pathlib.Path(sys.argv[1]) / (pkg["name"] + "-" + pkg["version"])
    for f in root.iterdir():
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")):
            dest.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(f, dest / f.name)
    if not dest.is_dir():
        sys.exit(f"Missing notices: {root.name}")
' "$dest/licenses/crates"

cd dist
"./$package/freeze-shot" --config "$package/freeze-shot.conf" --check-config
tar -czf "$package.tar.gz" "$package"
sha256sum "$package.tar.gz" > "$package.tar.gz.sha256"
