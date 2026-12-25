#!/usr/bin/env bash
# Convert all compiled userspace ELF programs into raw, position-independent
# binaries ready to be packed into the initrd image.
set -euo pipefail

script_dir="$(cd "$(dirname "$0")" && pwd)"
root_dir="$(cd "$script_dir/.." && pwd)"
profile="${1:-debug}"

target_dir="${CARGO_TARGET_DIR:-$root_dir/target}"
profile_dir="$target_dir/x86_64-unknown-none/$profile"
out_dir="$script_dir/packed"

if [[ ! -d "$profile_dir" ]]; then
    echo "missing $profile_dir; build userspace first" >&2
    exit 1
fi

objcopy=""
for candidate in llvm-objcopy rust-objcopy objcopy; do
    if command -v "$candidate" >/dev/null 2>&1; then
        objcopy="$candidate"
        break
    fi
done
if [[ -z "$objcopy" ]]; then
    echo "no objcopy tool found (try llvm-objcopy or objcopy)" >&2
    exit 1
fi

rm -rf "$out_dir"
mkdir -p "$out_dir"

shopt -s nullglob
found=0
for elf in "$profile_dir"/*; do
    [[ -f "$elf" ]] || continue
    [[ "$(basename "$elf")" == "kernel" ]] && continue

    # Only pack ELF executables.
    magic="$(head -c 4 "$elf" | od -An -tx1 | tr -d ' \n')"
    [[ "$magic" == "7f454c46" ]] || continue

    name="$(basename "$elf")"
    raw="$out_dir/$name"

    "$objcopy" -O binary "$elf" "$raw"

    # objcopy omits NOBITS .bss sections. Pad the raw image with zeros up to
    # __image_end so that the file covers the whole linked memory image.
    image_end="$(readelf -sW "$elf" | awk '$8 == "__image_end" { print $2; exit }')"
    if [[ -n "$image_end" ]]; then
        size=$((16#$image_end))
        python3 - "$raw" "$size" <<'PY'
import sys
from pathlib import Path

path = Path(sys.argv[1])
size = int(sys.argv[2])
data = path.read_bytes()
if len(data) < size:
    data += b"\0" * (size - len(data))
    path.write_bytes(data)
PY
    fi

    echo "packed $name -> packed/$name ($(wc -c < "$raw") bytes)"
    found=$((found + 1))
done

if [[ "$found" -eq 0 ]]; then
    echo "no userspace ELF programs found in $profile_dir" >&2
    exit 1
fi
