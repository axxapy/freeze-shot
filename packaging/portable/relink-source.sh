#!/usr/bin/env bash
# Produce one architecture-independent source kit per release. Run at repo root.
set -euo pipefail
root=$PWD
deps=${FREEZE_SHOT_DEPS_DIR:-target/portable-deps}
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
kit=$work/freeze-shot-relink
mkdir -p "$kit/native" "$kit/.cargo" dist
# Only tracked files from the actual release revision. Never archive the local target or .git.
git archive "${GITHUB_SHA:-HEAD}" | tar -xf - -C "$kit"
cp -R "$deps/hyprlang" "$deps/hyprutils" "$kit/native/"
cp packaging/portable/RELINK.md "$kit/"
(
    cd "$kit"
    cargo vendor --locked --versioned-dirs vendor > .cargo/config.toml
    # Check that the source replacement is relocatable and covers all locked crates.
    CARGO_HOME="$work/empty" cargo metadata --frozen --features portable --format-version 1 >/dev/null
)
tar -czf "$root/dist/freeze-shot-relink.tar.gz" -C "$work" freeze-shot-relink
