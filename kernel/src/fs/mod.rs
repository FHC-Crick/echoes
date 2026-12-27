//! Initrd-backed file API. Paths are absolute; the image is a cpio archive.

pub mod cpio;

use crate::dev::block::ramdisk::INITRD;

// shortcut: fixed capacities keep frames small without a heap; raise once an allocator exists
const PATH_CAPACITY: usize = 128;
const READ_DIR_CAPACITY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    NotFound,
    Io,
}

pub type Result<T> = core::result::Result<T, Error>;

pub struct File {
    path: heapless::String<PATH_CAPACITY>,
    data: &'static [u8],
    is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct DirEntry {
    path: heapless::String<PATH_CAPACITY>,
    is_dir: bool,
    size: u32,
}

impl DirEntry {
    pub fn path(&self) -> &str {
        &self.path
    }

    #[allow(dead_code)]
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or("")
    }

    pub fn is_dir(&self) -> bool {
        self.is_dir
    }

    pub fn size(&self) -> u32 {
        self.size
    }
}

pub struct ReadDir {
    entries: heapless::Vec<DirEntry, READ_DIR_CAPACITY>,
    index: usize,
}

impl Iterator for ReadDir {
    type Item = DirEntry;

    fn next(&mut self) -> Option<Self::Item> {
        let entry = self.entries.get(self.index).cloned()?;
        self.index += 1;
        Some(entry)
    }
}

pub fn init() {
    let Some(initrd) = INITRD.get() else {
        log::warn!("no initrd loaded, skipping fs init.");
        return;
    };
    cpio::init(initrd);
}

pub fn open(path: &str) -> Result<File> {
    let path = normalize_path(path)?;
    if path.as_str() == "/" {
        return Ok(File {
            path,
            data: &[],
            is_dir: true,
        });
    }
    let entry = cpio::entries()
        .find(|entry| entry_name_matches(entry.name(), &path))
        .ok_or(Error::NotFound)?;
    let is_dir = cpio::is_dir(&entry);
    Ok(File {
        path,
        data: if is_dir { &[] } else { entry.file() },
        is_dir,
    })
}

pub fn read(file: File, buf: &mut [u8], start: usize, size: usize) -> Result<usize> {
    if file.is_dir || size > buf.len() {
        return Err(Error::Io);
    }
    let len = file.data.len();
    if start >= len {
        return Ok(0);
    }
    let end = start.checked_add(size).ok_or(Error::Io)?.min(len);
    let n = end - start;
    buf[..n].copy_from_slice(&file.data[start..end]);
    Ok(n)
}

pub fn read_dir(dir: &File) -> Result<ReadDir> {
    if !dir.is_dir {
        return Err(Error::Io);
    }
    let mut entries = heapless::Vec::new();
    for entry in cpio::entries() {
        let mut path = heapless::String::<PATH_CAPACITY>::new();
        if archive_path(entry.name(), &mut path).is_err() {
            continue;
        }
        let (parent, _) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
        let parent = if parent.is_empty() { "/" } else { parent };
        if parent != dir.path.as_str() {
            continue;
        }
        let is_dir = cpio::is_dir(&entry);
        let item = DirEntry {
            path: path.clone(),
            is_dir,
            size: if is_dir { 0 } else { entry.file().len() as u32 },
        };
        if entries.push(item).is_err() {
            break;
        }
    }
    Ok(ReadDir { entries, index: 0 })
}

fn normalize_path(path: &str) -> Result<heapless::String<PATH_CAPACITY>> {
    let mut out = heapless::String::new();
    out.push('/').map_err(|_| Error::Io)?;
    let mut first = true;
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if !first {
            out.push('/').map_err(|_| Error::Io)?;
        }
        out.push_str(part).map_err(|_| Error::Io)?;
        first = false;
    }
    Ok(out)
}

fn archive_path(
    name: &str,
    out: &mut heapless::String<PATH_CAPACITY>,
) -> core::result::Result<(), ()> {
    let name = name.strip_prefix("./").unwrap_or(name);
    let name = name.strip_prefix('/').unwrap_or(name);
    out.clear();
    out.push('/').map_err(|_| ())?;
    out.push_str(name).map_err(|_| ())?;
    Ok(())
}

fn entry_name_matches(name: &str, path: &str) -> bool {
    let name = name.strip_prefix("./").unwrap_or(name);
    let name = name.strip_prefix('/').unwrap_or(name);
    let path = path.strip_prefix('/').unwrap_or(path);
    name == path
}
