#!/usr/bin/env bash
# cargo runner: cargo run [bios|uefi] [headless]
set -euo pipefail

shift # cargo passes the built host binary as the first argument

mode="uefi"
headless=false
for arg in "$@"; do
  case "$arg" in
    bios|uefi) mode="$arg" ;;
    headless) headless=true ;;
    *) echo "usage: cargo run [bios|uefi] [headless]" >&2; exit 2 ;;
  esac
done

root="$(cd "$(dirname "$0")/.." && pwd)"
img="$(find "$root/target" -name "$mode.img" -exec stat -f '%m %N' {} + | sort -rn | head -1 | cut -d' ' -f2-)"
[ -n "$img" ] || { echo "missing $mode.img; run cargo build first" >&2; exit 1; }

qemu_args=(-drive "format=raw,file=$img" -serial stdio --no-reboot)
if $headless; then
  qemu_args+=(-display none)
fi

if [ "$mode" = "uefi" ]; then
  ovmf_code="${OVMF_CODE:-/opt/homebrew/share/qemu/edk2-x86_64-code.fd}"
  ovmf_vars_src="${OVMF_VARS:-/opt/homebrew/share/qemu/edk2-i386-vars.fd}"
  ovmf_vars="$root/target/ovmf-vars.fd"
  [ -f "$ovmf_vars" ] || cp "$ovmf_vars_src" "$ovmf_vars"
  qemu_args=(
    -drive "if=pflash,format=raw,readonly=on,file=$ovmf_code"
    -drive "if=pflash,format=raw,file=$ovmf_vars"
    "${qemu_args[@]}"
  )
fi

exec qemu-system-x86_64 "${qemu_args[@]}"
