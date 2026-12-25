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

# Pick the newest disk image (bash's -nt avoids BSD/GNU stat format differences).
img=""
while IFS= read -r candidate; do
  if [[ -z "$img" || "$candidate" -nt "$img" ]]; then
    img="$candidate"
  fi
done < <(find "$root/target" -name "$mode.img" -type f)
[ -n "$img" ] || { echo "missing $mode.img; run cargo build first" >&2; exit 1; }

qemu_args=(-drive "format=raw,file=$img" -serial stdio --no-reboot)
if $headless; then
  qemu_args+=(-display none)
fi

if [ "$mode" = "uefi" ]; then
  # OVMF locations differ between macOS (Homebrew) and Linux distros.
  # Set OVMF_CODE / OVMF_VARS to override auto-detection.
  if [ -z "${OVMF_CODE:-}" ]; then
    for candidate in \
      /opt/homebrew/share/qemu/edk2-x86_64-code.fd \
      /usr/local/share/qemu/edk2-x86_64-code.fd \
      /usr/share/OVMF/OVMF_CODE_4M.fd \
      /usr/share/OVMF/OVMF_CODE.fd \
      /usr/share/ovmf/x64/OVMF_CODE.fd; do
      if [ -f "$candidate" ]; then
        OVMF_CODE="$candidate"
        break
      fi
    done
  fi
  [ -n "${OVMF_CODE:-}" ] || { echo "missing OVMF firmware; set OVMF_CODE (and OVMF_VARS if split)" >&2; exit 1; }

  ovmf_dir="$(dirname "$OVMF_CODE")"
  if [ -z "${OVMF_VARS:-}" ]; then
    code_name="$(basename "$OVMF_CODE")"
    for candidate in \
      "${ovmf_dir}/${code_name/CODE/VARS}" \
      "$ovmf_dir/edk2-i386-vars.fd" \
      "$ovmf_dir/OVMF_VARS_4M.fd" \
      "$ovmf_dir/OVMF_VARS.fd"; do
      if [ "$candidate" != "$OVMF_CODE" ] && [ -f "$candidate" ]; then
        OVMF_VARS="$candidate"
        break
      fi
    done
  fi

  if [ -n "${OVMF_VARS:-}" ]; then
    ovmf_vars="$root/target/ovmf-vars.fd"
    cp -f "$OVMF_VARS" "$ovmf_vars"
    qemu_args=(
      -drive "if=pflash,format=raw,readonly=on,file=$OVMF_CODE"
      -drive "if=pflash,format=raw,file=$ovmf_vars"
      "${qemu_args[@]}"
    )
  else
    # Combined code+vars firmware (e.g. OVMF.fd)
    qemu_args=(-bios "$OVMF_CODE" "${qemu_args[@]}")
  fi
fi

exec qemu-system-x86_64 "${qemu_args[@]}"
