use bootloader_api::BootInfo;
use embedded_sdmmc::{Block, BlockCount, BlockIdx};

use crate::dev::block::BlockDevice;

#[derive(Clone, Copy)]
pub struct RamDisk {
    base: usize,
    size: usize,
    block_size: usize,
}

impl RamDisk {
    pub const fn new(base: usize, size: usize) -> Self {
        Self {
            base,
            size,
            block_size: 512,
        }
    }
}

impl BlockDevice for RamDisk {
    fn block_size(&self) -> usize {
        self.block_size
    }

    fn read_block(&self, buf: &mut [u8], start: usize, size: usize) -> Result<usize, ()> {
        let total_blocks = self.size / self.block_size;
        if start.checked_add(size).ok_or(())? > total_blocks {
            return Err(());
        }
        let len = size * self.block_size;
        if buf.len() < len {
            return Err(());
        }
        let offset = start * self.block_size;
        // SAFETY: the range was bounds-checked against self.size, and base is the
        // bootloader's mapping of the ramdisk, valid for the kernel's lifetime.
        unsafe {
            core::ptr::copy_nonoverlapping(
                (self.base as *const u8).add(offset),
                buf.as_mut_ptr(),
                len,
            );
        }
        Ok(len)
    }
}

#[derive(Debug)]
pub enum RamDiskError {
    OutOfRange,
    WriteUnsupported,
}

impl core::fmt::Display for RamDiskError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::OutOfRange => f.write_str("block index out of range"),
            Self::WriteUnsupported => f.write_str("ramdisk is read-only"),
        }
    }
}

impl core::error::Error for RamDiskError {}

impl embedded_sdmmc::BlockDevice for RamDisk {
    type Error = RamDiskError;

    fn read(&self, blocks: &mut [Block], start_block_idx: BlockIdx) -> Result<(), Self::Error> {
        let start = start_block_idx.0 as usize;
        for (offset, block) in blocks.iter_mut().enumerate() {
            self.read_block(&mut block.contents, start + offset, 1)
                .map_err(|_| RamDiskError::OutOfRange)?;
        }
        Ok(())
    }

    fn write(&self, _blocks: &[Block], _start_block_idx: BlockIdx) -> Result<(), Self::Error> {
        Err(RamDiskError::WriteUnsupported)
    }

    fn num_blocks(&self) -> Result<BlockCount, Self::Error> {
        Ok(BlockCount((self.size / self.block_size) as u32))
    }
}

pub static INITRD: spin::Once<RamDisk> = spin::Once::new();

pub fn init(bootinfo: &'static BootInfo) {
    let initrd_size = bootinfo.ramdisk_len;
    let Some(initrd_base) = bootinfo.ramdisk_addr.into_option() else {
        log::warn!("no initrd loaded, skipping initrd init.");
        return;
    };

    INITRD.call_once(|| RamDisk::new(initrd_base as usize, initrd_size as usize));
}
