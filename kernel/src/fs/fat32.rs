use embedded_sdmmc::{Mode, RawVolume, TimeSource, Timestamp, VolumeIdx, VolumeManager};

use crate::dev::block::ramdisk::RamDisk;

pub(crate) struct DummyTime;

impl TimeSource for DummyTime {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp {
            year_since_1970: 56,
            zero_indexed_month: 0,
            zero_indexed_day: 0,
            hours: 0,
            minutes: 0,
            seconds: 0,
        }
    }
}

pub type Fat32 = VolumeManager<RamDisk, DummyTime>;

static FAT32: spin::Once<spin::Mutex<Fat32>> = spin::Once::new();
static VOLUME: spin::Once<RawVolume> = spin::Once::new();

pub fn init(dev: RamDisk) {
    FAT32.call_once(|| spin::Mutex::new(VolumeManager::new(dev, DummyTime)));
    with_fs(|fs| {
        VOLUME.call_once(|| fs.open_raw_volume(VolumeIdx(0)).unwrap());
    });
    with_fs(verify);
}

pub fn with_fs<R>(f: impl FnOnce(&Fat32) -> R) -> R {
    let fs = FAT32.get().expect("fat32 not initialized").lock();
    f(&fs)
}

pub fn volume() -> RawVolume {
    *VOLUME.get().expect("fat32 volume not initialized")
}

fn verify(fs: &Fat32) {
    let root = fs.open_root_dir(volume()).unwrap();
    let bin = fs.open_dir(root, "BIN").unwrap();
    let _ = fs.close_dir(root);
    let file = fs
        .open_long_name_file_in_dir(bin, "helloworld", Mode::ReadOnly)
        .unwrap();
    let _ = fs.close_dir(bin);
    let mut head = [0u8; 4];
    let n = fs.read(file, &mut head).unwrap();
    log::info!(
        "fat32: /bin/helloworld len={} head={:02x?}",
        fs.file_length(file).unwrap(),
        &head[..n]
    );
    let _ = fs.close_file(file);
}
