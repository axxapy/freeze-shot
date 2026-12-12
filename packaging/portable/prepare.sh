#!/usr/bin/env bash
# Fetch only during explicit preparation, never in build.rs. Cached archives are verified too.
set -euo pipefail
work=${1:-target/portable-deps}
mkdir -p "$work"
cd "$work"
prepare() {
    local name=$1 version=$2 sha=$3
    if [[ ! -f $name.tar.gz ]]; then
        curl -fsSL --retry 3 "https://github.com/hyprwm/$name/archive/refs/tags/v$version.tar.gz" -o "$name.tar.gz.tmp"
        mv "$name.tar.gz.tmp" "$name.tar.gz"
    fi
    echo "$sha  $name.tar.gz" | sha256sum -c -
    if [[ -e $name ]]; then
        echo "Refusing to overwrite $PWD/$name; use a fresh directory to preserve local edits." >&2
        exit 1
    fi
    mkdir "$name"
    tar -xzf "$name.tar.gz" --strip-components=1 -C "$name"
}
prepare hyprutils 0.14.5 99003c2402a7be3a1bc0895e2b19cd9d177a5d995e42f649343245a4c49373cb
prepare hyprlang 0.6.8 d10a0778b646e04d83e8b90cc0f764fb96958c01a15c3c0678d95a40fc647ed5
