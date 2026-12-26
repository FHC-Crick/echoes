#!/usr/bin/env python3
"""Pack the raw userspace binaries into a newc cpio initrd image.

Every file in userspace/packed/ is stored as bin/<name> in a fresh cpio archive.
"""

from __future__ import annotations

import os
from pathlib import Path

MAGIC = b"070701"
DIR_MODE = 0o040755
FILE_MODE = 0o100644
TRAILER = "TRAILER!!!"


def newc_entry(ino: int, name: str, data: bytes, mode: int) -> bytes:
    encoded_name = name.encode("utf-8") + b"\0"
    header = MAGIC + b"".join(
        f"{value:08x}".encode("ascii")
        for value in (
            ino,
            mode,
            0,  # uid
            0,  # gid
            1,  # nlink
            0,  # mtime
            len(data),
            0,  # devmajor
            0,  # devminor
            0,  # rdevmajor
            0,  # rdevminor
            len(encoded_name),
            0,  # checksum (unused for newc)
        )
    )
    entry = bytearray(header) + encoded_name
    entry += b"\0" * (-len(entry) % 4)
    entry += data
    entry += b"\0" * (-len(entry) % 4)
    return bytes(entry)


def build_image(source_dir: Path) -> tuple[bytes, int]:
    programs = sorted(p for p in source_dir.iterdir() if p.is_file())
    if not programs:
        raise SystemExit(f"no packed binaries found in {source_dir}")
    image = bytearray()
    ino = 1
    image += newc_entry(ino, "bin", b"", DIR_MODE)
    for program in programs:
        ino += 1
        image += newc_entry(ino, f"bin/{program.name}", program.read_bytes(), FILE_MODE)
    ino += 1
    image += newc_entry(ino, TRAILER, b"", 0)
    return bytes(image), len(programs)


def main() -> None:
    script_dir = Path(__file__).resolve().parent
    root_dir = script_dir.parent
    source_dir = script_dir / "packed"

    target_dir = os.environ.get("CARGO_TARGET_DIR")
    if target_dir:
        target_path = Path(target_dir)
        if not target_path.is_absolute():
            target_path = root_dir / target_path
    else:
        target_path = root_dir / "target"

    output = target_path / "initrd.img"
    if not source_dir.is_dir():
        raise SystemExit(f"missing {source_dir}; run pack.sh first")
    output.parent.mkdir(parents=True, exist_ok=True)
    image, count = build_image(source_dir)
    output.write_bytes(image)
    print(f"created {output} ({count} programs in /bin)")


if __name__ == "__main__":
    main()
