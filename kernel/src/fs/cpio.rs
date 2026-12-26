use cpio_reader::{Entry, Mode};

use crate::dev::block::ramdisk::RamDisk;

static IMAGE: spin::Once<&'static [u8]> = spin::Once::new();

pub fn init(dev: &RamDisk) {
    IMAGE.call_once(|| dev.as_slice());
}

fn image() -> &'static [u8] {
    *IMAGE.get().expect("cpio not initialized")
}

pub fn entries() -> impl Iterator<Item = Entry<'static>> {
    cpio_reader::iter_files(image())
}

pub fn is_dir(entry: &Entry<'static>) -> bool {
    entry.mode().contains(Mode::DIRECTORY)
}
