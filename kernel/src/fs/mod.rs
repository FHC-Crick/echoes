pub mod fat32;

use core::ops::ControlFlow;

use embedded_sdmmc::filesystem::ToShortFileName;
use embedded_sdmmc::{LfnBuffer, Mode, RawDirectory, RawFile};

pub use embedded_sdmmc::{DirEntry, ShortFileName};

use crate::dev::block::ramdisk::INITRD;
use crate::fs::fat32::Fat32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Io,
}

pub type Result<T> = core::result::Result<T, Error>;
#[allow(dead_code)]
pub struct File(RawFile);

pub struct Dir(RawDirectory);

impl Dir {
    pub fn open_dir<N: ToShortFileName>(&self, name: N) -> Result<Dir> {
        fat32::with_fs(|fs| fs.open_dir(self.0, name).map(Dir).map_err(map_err))
    }

    pub fn for_each(&self, mut f: impl FnMut(&DirEntry, Option<&str>)) -> Result<()> {
        let mut buf = [0u8; 256];
        let mut lfn = LfnBuffer::new(&mut buf);
        fat32::with_fs(|fs| {
            fs.iterate_dir_lfn(self.0, &mut lfn, |entry, name| {
                f(entry, name);
                ControlFlow::Continue(())
            })
            .map_err(map_err)
        })
    }
}

impl Drop for File {
    fn drop(&mut self) {
        fat32::with_fs(|fs| {
            let _ = fs.close_file(self.0);
        });
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        fat32::with_fs(|fs| {
            let _ = fs.close_dir(self.0);
        });
    }
}

pub fn init() {
    let Some(initrd) = INITRD.get() else {
        log::warn!("no initrd loaded, skipping fs init.");
        return;
    };
    fat32::init(*initrd);
}

#[allow(dead_code)]
pub fn open(path: &str) -> Result<File> {
    let (dir_path, name) = path.rsplit_once('/').unwrap_or(("", path));
    if name.is_empty() {
        return Err(Error::NotFound);
    }
    fat32::with_fs(|fs| {
        let dir = open_dir_raw(fs, dir_path)?;
        // Try the long name first; fall back to the 8.3 short name.
        let file = fs
            .open_long_name_file_in_dir(dir, name, Mode::ReadOnly)
            .or_else(|_| fs.open_file_in_dir(dir, name, Mode::ReadOnly));
        let _ = fs.close_dir(dir);
        file.map(File).map_err(map_err)
    })
}

pub fn open_dir(path: &str) -> Result<Dir> {
    fat32::with_fs(|fs| open_dir_raw(fs, path).map(Dir))
}

fn open_dir_raw(fs: &Fat32, path: &str) -> Result<RawDirectory> {
    let mut dir = fs.open_root_dir(fat32::volume()).map_err(map_err)?;
    for part in path.split('/').filter(|p| !p.is_empty()) {
        let next = match fs.open_dir(dir, part) {
            Ok(next) => next,
            Err(e) => {
                let _ = fs.close_dir(dir);
                return Err(map_err(e));
            }
        };
        let _ = fs.close_dir(dir);
        dir = next;
    }
    Ok(dir)
}

fn map_err<E: core::error::Error>(e: embedded_sdmmc::Error<E>) -> Error {
    match e {
        embedded_sdmmc::Error::NotFound => Error::NotFound,
        _ => Error::Io,
    }
}
