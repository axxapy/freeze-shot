#!/usr/bin/env bash
# Inspect direct dependencies without executing the input or depending on ldd's output.
set -euo pipefail
export LC_ALL=C
elf=$(readelf -d "${2:?expected mode and path to ELF binary}")
needed=$(awk -F '[][]' '/\(NEEDED\)/ {print $2}' <<< "$elf")
printf '%s dependencies:\n%s\n' "$1" "$needed"
case $1 in
    portable)
        grep -Fxq libc.so.6 <<< "$needed"
        if grep -E '\((RPATH|RUNPATH)\)' <<< "$elf"; then
            echo 'Unexpected runtime search path' >&2
            exit 1
        fi
        while read -r name; do
            case $name in
                libc.so.6|libm.so.6|ld-linux-x86-64.so.2|ld-linux-aarch64.so.1) ;;
                *) echo "Unexpected portable dependency: $name" >&2; exit 1 ;;
            esac
        done <<< "$needed"
        ;;
    dynamic) grep -Eq '^libhyprlang\.so(\.[0-9]+)*$' <<< "$needed" ;;
    *) echo 'Expected portable or dynamic' >&2; exit 2 ;;
esac
