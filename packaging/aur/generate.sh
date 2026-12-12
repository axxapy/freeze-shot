#!/usr/bin/env bash
# Run as a non-root user on Arch Linux. No installation or AUR credentials needed.
set -euo pipefail
export LC_ALL=C
if (( $# != 4 )); then
    echo "usage: $0 TAG COMMIT SOURCE_ARCHIVE OUTPUT_DIR" >&2
    echo "       $0 TAG --bin RELEASE_ASSET_DIR OUTPUT_DIR" >&2
    exit 2
fi
tag=$1 input=$3 dest=$4
templates=$(dirname "$0")
if [[ $tag =~ ^v?([0-9]+\.[0-9]+\.[0-9]+)(-([a-zA-Z][a-zA-Z0-9.-]*))?$ ]]; then
    # In Arch versions, 1.2.3rc.1 sorts before 1.2.3. Hyphens are not allowed.
    version=${BASH_REMATCH[1]}${BASH_REMATCH[3]//-/.}
else
    echo 'Expected a version tag like v1.2.3 or v1.2.3-rc.1' >&2
    exit 2
fi

if [[ $2 == --bin ]]; then
    declare -A sums
    for arch in x86_64 aarch64; do
        base="freeze-shot-linux-$arch"
        archive="$input/$base.tar.gz"
        sum=$(sha256sum < "$archive")
        sum=${sum%% *}
        # Check the exact file, not a path supplied by the checksum file.
        [[ $(<"$archive.sha256") == "$sum  $base.tar.gz" ]] || {
            echo "Checksum mismatch for $base.tar.gz" >&2
            exit 1
        }
        bsdtar -tf "$archive" "$base/"{freeze-shot,LICENSE,README.md,freeze-shot.conf,RELINK.md,licenses/LGPL-3.0.txt,licenses/GPL-3.0.txt} >/dev/null
        sums[$arch]=$sum
    done
    mkdir -p "$dest"
    sed -e "s/@VERSION@/$version/g" -e "s/@TAG@/$tag/g" \
        -e "s/@X86_64@/${sums[x86_64]}/g" -e "s/@AARCH64@/${sums[aarch64]}/g" \
        "$templates/PKGBUILD-bin.in" > "$dest/PKGBUILD"
else
    commit=$2
    [[ $commit =~ ^[0-9a-f]{40}$ ]] || { echo 'Expected a full commit SHA' >&2; exit 2; }
    [[ -s $input ]] || { echo 'Missing source archive' >&2; exit 1; }
    bsdtar -tf "$input" "freeze-shot-$commit/Cargo.lock" >/dev/null
    sum=$(sha256sum < "$input")
    mkdir -p "$dest"
    sed -e "s/@VERSION@/$version/g" -e "s/@COMMIT@/$commit/g" -e "s/@SHA256@/${sum%% *}/g" \
        "$templates/PKGBUILD.in" > "$dest/PKGBUILD"
fi
(cd "$dest" && makepkg --printsrcinfo > .SRCINFO)
