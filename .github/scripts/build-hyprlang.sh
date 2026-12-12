#!/usr/bin/env bash
# Build the native dependencies outside the checkout. Release binaries use the
# system's libhyprlang.so.2 at runtime, not a private copy or a CI-specific RPATH.
set -euo pipefail
work=${1:?usage: build-hyprlang.sh WORK_DIR}
mkdir -p "$work"
cd "$work"
prefix=$PWD/prefix
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
export LD_LIBRARY_PATH="$prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

build() {
    local name=$1 version=$2 sha=$3
    if [[ ! -f $name.tar.gz ]]; then
        curl -fsSL --retry 3 "https://github.com/hyprwm/$name/archive/refs/tags/v$version.tar.gz" -o "$name.tar.gz"
    fi
    echo "$sha  $name.tar.gz" | sha256sum -c -
    tar -xzf "$name.tar.gz"
    cmake -S "$name-$version" -B "build-$name" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib
    cmake --build "build-$name" --target "$name" --parallel 2
    cmake --install "build-$name"
}

build hyprutils 0.14.5 99003c2402a7be3a1bc0895e2b19cd9d177a5d995e42f649343245a4c49373cb
build hyprlang 0.6.8 d10a0778b646e04d83e8b90cc0f764fb96958c01a15c3c0678d95a40fc647ed5
