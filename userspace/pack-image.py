#!/usr/bin/env python3
"""Pack the raw userspace binaries into a FAT32 initrd image.

Every file in userspace/packed/ is copied to /bin/<name> in a freshly created
FAT32 filesystem image stored at userspace/initrd.img.
"""

from __future__ import annotations

import os
import struct
import sys
from pathlib import Path

SECTOR_SIZE = 512
PARTITION_START_SECTOR = 1  # sector 0 is the MBR; FAT32 volume starts after it
SECTORS_PER_CLUSTER = 1
RESERVED_SECTORS = 32
NUM_FATS = 2
NUM_HEADS = 255
SECTORS_PER_TRACK = 63
TOTAL_SECTORS = 34 * 1024 * 1024 // SECTOR_SIZE  # 34 MiB, >65525 clusters
ROOT_CLUSTER = 2
FSINFO_SECTOR = 1
BACKUP_BOOT_SECTOR = 6
BACKUP_FSINFO_SECTOR = 7

ATTR_DIRECTORY = 0x10
ATTR_ARCHIVE = 0x20
ATTR_LFN = 0x0F

# 2026-01-01 00:00:00 in DOS date/time format.
DOS_DATE = ((2026 - 1980) << 9) | (1 << 5) | 1
DOS_TIME = 0


def compute_fat_layout(total_sectors: int) -> tuple[int, int]:
    """Return (fat_sectors, data_clusters) for the chosen geometry."""
    fat_sectors = 1
    while True:
        data_sectors = total_sectors - RESERVED_SECTORS - NUM_FATS * fat_sectors
        clusters = data_sectors // SECTORS_PER_CLUSTER
        needed = ((clusters + 2) * 4 + SECTOR_SIZE - 1) // SECTOR_SIZE
        if needed == fat_sectors:
            return fat_sectors, clusters
        fat_sectors = needed


FAT_SECTORS, TOTAL_CLUSTERS = compute_fat_layout(TOTAL_SECTORS)
FIRST_DATA_SECTOR = RESERVED_SECTORS + NUM_FATS * FAT_SECTORS

if TOTAL_CLUSTERS < 65525:
    raise SystemExit("image is too small to be a valid FAT32 volume")


def short_name_checksum(short11: bytes) -> int:
    checksum = 0
    for byte in short11:
        checksum = (((checksum & 1) << 7) + (checksum >> 1) + byte) & 0xFF
    return checksum


def make_short_name(name: str, used: set[bytes]) -> tuple[bytes, str]:
    """Generate a unique 8.3 short name for *name*."""
    upper = name.upper()
    if "." in upper:
        base, ext = upper.split(".", 1)
    else:
        base, ext = upper, ""

    def clean(part: str) -> str:
        return "".join(
            c if (c.isalnum() or c in "$%'-_@~`!(){}^#&") else "_" for c in part
        )

    base, ext = clean(base), clean(ext)[:3]

    if 0 < len(base) <= 8 and len(ext) <= 3:
        candidate = (base.ljust(8) + ext.ljust(3)).encode("ascii")
        if candidate not in used:
            used.add(candidate)
            return candidate, (base + ("." + ext if ext else ""))

    index = 1
    while True:
        tail = f"~{index}"
        trimmed = base[: 8 - len(tail)] + tail
        candidate = (trimmed.ljust(8) + ext.ljust(3)).encode("ascii")
        if candidate not in used:
            used.add(candidate)
            return candidate, (trimmed + ("." + ext if ext else ""))
        index += 1


def lfn_entries(long_name: str, short11: bytes) -> list[bytes]:
    """Create the long-file-name entries for *long_name*."""
    checksum = short_name_checksum(short11)
    chars = list(long_name.encode("utf-16le"))
    code_units = [
        chars[i] | (chars[i + 1] << 8) for i in range(0, len(chars), 2)
    ]

    pieces = [code_units[i : i + 13] for i in range(0, len(code_units), 13)]
    entries: list[bytes] = []
    for index, piece in enumerate(pieces):
        ordinal = index + 1
        if index == len(pieces) - 1:
            ordinal |= 0x40
        padded = piece + [0] * (13 - len(piece))
        if len(piece) < 13:
            padded[len(piece)] = 0x0000
            for i in range(len(piece) + 1, 13):
                padded[i] = 0xFFFF

        entry = bytearray(32)
        entry[0] = ordinal
        struct.pack_into("<5H", entry, 1, *padded[0:5])
        entry[11] = ATTR_LFN
        entry[12] = 0
        entry[13] = checksum
        struct.pack_into("<6H", entry, 14, *padded[5:11])
        struct.pack_into("<H", entry, 26, 0)
        struct.pack_into("<2H", entry, 28, *padded[11:13])
        entries.append(bytes(entry))
    return list(reversed(entries))


def short_entry(
    short11: bytes,
    attr: int,
    first_cluster: int,
    size: int,
) -> bytes:
    entry = bytearray(32)
    entry[0:11] = short11
    entry[11] = attr
    entry[12] = 0
    struct.pack_into("<H", entry, 14, DOS_TIME)
    struct.pack_into("<H", entry, 16, DOS_DATE)
    struct.pack_into("<H", entry, 18, DOS_DATE)
    struct.pack_into("<H", entry, 20, (first_cluster >> 16) & 0xFFFF)
    struct.pack_into("<H", entry, 22, DOS_TIME)
    struct.pack_into("<H", entry, 24, DOS_DATE)
    struct.pack_into("<H", entry, 26, first_cluster & 0xFFFF)
    struct.pack_into("<I", entry, 28, size)
    return bytes(entry)


def make_entry(name: str, attr: int, first_cluster: int, size: int, used: set[bytes]) -> bytes:
    short11, short_display = make_short_name(name, used)
    entry = short_entry(short11, attr, first_cluster, size)
    if name != short_display:
        return b"".join(lfn_entries(name, short11)) + entry
    return entry


class Fat32Image:
    def __init__(self) -> None:
        self.data = bytearray(TOTAL_SECTORS * SECTOR_SIZE)
        self.fat = bytearray(FAT_SECTORS * SECTOR_SIZE)
        self.next_cluster = 2
        struct.pack_into("<II", self.fat, 0, 0x0FFFFFF8, 0x0FFFFFFF)

    def cluster_offset(self, cluster: int) -> int:
        sector = FIRST_DATA_SECTOR + (cluster - 2) * SECTORS_PER_CLUSTER
        return sector * SECTOR_SIZE

    def allocate_chain(self, count: int) -> list[int]:
        if count <= 0:
            return []
        first = self.next_cluster
        last = first + count
        if last - 2 > TOTAL_CLUSTERS:
            raise SystemExit("out of space in FAT32 image")
        clusters = list(range(first, last))
        self.next_cluster = last
        for current, following in zip(clusters, clusters[1:]):
            struct.pack_into("<I", self.fat, current * 4, following)
        struct.pack_into("<I", self.fat, clusters[-1] * 4, 0x0FFFFFFF)
        return clusters

    def write_chain(self, clusters: list[int], payload: bytes) -> None:
        cluster_size = SECTOR_SIZE * SECTORS_PER_CLUSTER
        padded = payload.ljust(len(clusters) * cluster_size, b"\0")
        for index, cluster in enumerate(clusters):
            start = index * cluster_size
            offset = self.cluster_offset(cluster)
            self.data[offset : offset + cluster_size] = padded[start : start + cluster_size]

    def write_metadata(self) -> None:
        boot = bytearray(SECTOR_SIZE)
        boot[0:3] = b"\xeb\x58\x90"
        boot[3:11] = b"MSWIN4.1"
        struct.pack_into("<H", boot, 11, SECTOR_SIZE)
        boot[13] = SECTORS_PER_CLUSTER
        struct.pack_into("<H", boot, 14, RESERVED_SECTORS)
        boot[16] = NUM_FATS
        struct.pack_into("<H", boot, 17, 0)  # RootEntCnt
        struct.pack_into("<H", boot, 19, 0)  # TotSec16
        boot[21] = 0xF8
        struct.pack_into("<H", boot, 22, 0)  # FATSz16
        struct.pack_into("<H", boot, 24, SECTORS_PER_TRACK)
        struct.pack_into("<H", boot, 26, NUM_HEADS)
        struct.pack_into("<I", boot, 28, PARTITION_START_SECTOR)  # HiddenSectors
        struct.pack_into("<I", boot, 32, TOTAL_SECTORS)
        struct.pack_into("<I", boot, 36, FAT_SECTORS)
        struct.pack_into("<H", boot, 40, 0)  # ExtFlags
        struct.pack_into("<H", boot, 42, 0)  # FSVer
        struct.pack_into("<I", boot, 44, ROOT_CLUSTER)
        struct.pack_into("<H", boot, 48, FSINFO_SECTOR)
        struct.pack_into("<H", boot, 50, BACKUP_BOOT_SECTOR)
        boot[64] = 0x80
        boot[65] = 0
        boot[66] = 0x29
        struct.pack_into("<I", boot, 67, 0x12345678)
        boot[71:82] = b"ECHOESINIT "
        boot[82:90] = b"FAT32   "
        boot[510:512] = b"\x55\xaa"

        allocated = self.next_cluster - 2
        free_clusters = TOTAL_CLUSTERS - allocated
        next_free = self.next_cluster if free_clusters > 0 else 0xFFFFFFFF

        fsinfo = bytearray(SECTOR_SIZE)
        struct.pack_into("<I", fsinfo, 0, 0x41615252)
        struct.pack_into("<I", fsinfo, 484, 0x61417272)
        struct.pack_into("<I", fsinfo, 488, free_clusters)
        struct.pack_into("<I", fsinfo, 492, next_free)
        struct.pack_into("<I", fsinfo, 508, 0xAA550000)

        self.data[0:SECTOR_SIZE] = boot
        self.data[SECTOR_SIZE : 2 * SECTOR_SIZE] = fsinfo
        backup_boot = BACKUP_BOOT_SECTOR * SECTOR_SIZE
        self.data[backup_boot : backup_boot + SECTOR_SIZE] = boot
        backup_fsinfo = BACKUP_FSINFO_SECTOR * SECTOR_SIZE
        self.data[backup_fsinfo : backup_fsinfo + SECTOR_SIZE] = fsinfo

        fat_bytes = bytes(self.fat)
        for index in range(NUM_FATS):
            offset = (RESERVED_SECTORS + index * FAT_SECTORS) * SECTOR_SIZE
            self.data[offset : offset + len(fat_bytes)] = fat_bytes

    def save(self, path: Path) -> None:
        self.write_metadata()
        mbr = bytearray(SECTOR_SIZE)
        # Partition 1: FAT32 LBA (0x0C), starting right after the MBR.
        struct.pack_into(
            "<B3sB3sII",
            mbr,
            446,
            0x00,
            b"\0\0\0",
            0x0C,
            b"\0\0\0",
            PARTITION_START_SECTOR,
            TOTAL_SECTORS,
        )
        mbr[510:512] = b"\x55\xaa"
        path.write_bytes(bytes(mbr) + self.data)


def build_image(source_dir: Path, output: Path) -> int:
    programs = sorted(p for p in source_dir.iterdir() if p.is_file())
    if not programs:
        raise SystemExit(f"no packed binaries found in {source_dir}")

    image = Fat32Image()
    cluster_size = SECTOR_SIZE * SECTORS_PER_CLUSTER

    # Allocate the root directory cluster first so it stays at cluster 2.
    root_clusters = image.allocate_chain(1)
    assert root_clusters == [ROOT_CLUSTER]

    bin_used: set[bytes] = set()
    bin_directory = bytearray()
    for program in programs:
        payload = program.read_bytes()
        cluster_count = max(1, (len(payload) + cluster_size - 1) // cluster_size)
        clusters = image.allocate_chain(cluster_count)
        image.write_chain(clusters, payload)
        bin_directory += make_entry(
            program.name,
            ATTR_ARCHIVE,
            clusters[0],
            len(payload),
            bin_used,
        )

    bin_cluster_count = max(1, (len(bin_directory) + cluster_size - 1) // cluster_size)
    bin_clusters = image.allocate_chain(bin_cluster_count)
    image.write_chain(bin_clusters, bytes(bin_directory))

    root_used: set[bytes] = set()
    root_directory = make_entry("bin", ATTR_DIRECTORY, bin_clusters[0], 0, root_used)
    image.write_chain(root_clusters, root_directory)

    image.save(output)
    return len(programs)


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
    count = build_image(source_dir, output)
    print(f"created {output} ({count} programs in /bin)")


if __name__ == "__main__":
    main()
