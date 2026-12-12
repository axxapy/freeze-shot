#!/usr/bin/env bash
# Render the animation twice: first for its global palette, then for the GIF.
set -euo pipefail
cd -- "$(dirname -- "$0")"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

read -ra cairo_flags <<< "$(pkg-config --cflags --libs cairo)"
"${CC:-cc}" -Wall -O2 demo.c -o "$work/demo" "${cairo_flags[@]}" -lm

# Cairo RGB24 uses four bytes per pixel in native byte order (BGRx on x86-64).
input=(-v error -y -f rawvideo -pix_fmt bgra -s 1280x500 -r 25 -i -)
"$work/demo" | ffmpeg "${input[@]}" -vf 'palettegen=stats_mode=full' \
    -frames:v 1 "$work/palette.png"
"$work/demo" | ffmpeg "${input[@]}" -i "$work/palette.png" \
    -lavfi 'paletteuse=dither=none:diff_mode=rectangle' \
    -loop 0 -gifflags +offsetting+transdiff "$work/demo.gif"

mkdir -p assets
mv -f -- "$work/demo.gif" assets/demo.gif
printf 'Rendered assets/demo.gif\n'
