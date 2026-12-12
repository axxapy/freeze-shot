#!/usr/bin/env bash
# Build temporary shared libraries for testing the default system-linked build.
set -euo pipefail
cd "${1:?usage: build-hyprlang.sh PREPARED_DEPS_DIR}"
prefix=$PWD/prefix
export PKG_CONFIG_PATH="$prefix/lib/pkgconfig${PKG_CONFIG_PATH:+:$PKG_CONFIG_PATH}"
export LD_LIBRARY_PATH="$prefix/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
for name in hyprutils hyprlang; do
    cmake -S "$name" -B "build-$name" -DCMAKE_BUILD_TYPE=Release \
        -DCMAKE_INSTALL_PREFIX="$prefix" -DCMAKE_INSTALL_LIBDIR=lib
    cmake --build "build-$name" --target "$name" --parallel 2
    cmake --install "build-$name"
done
