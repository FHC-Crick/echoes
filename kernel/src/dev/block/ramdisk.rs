use bootloader_api::BootInfo;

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

    pub fn as_slice(&self) -> &'static [u8] {
        // SAFETY: base/size describe the bootloader's ramdisk mapping, which is
        // valid for the kernel's lifetime.
        unsafe { core::slice::from_raw_parts(self.base as *const u8, self.size) }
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

pub static INITRD: spin::Once<RamDisk> = spin::Once::new();

pub fn init(bootinfo: &'static BootInfo) {
    let initrd_size = bootinfo.ramdisk_len;
    let Some(initrd_base) = bootinfo.ramdisk_addr.into_option() else {
        log::warn!("no initrd loaded, skipping initrd init.");
        return;
    };

    INITRD.call_once(|| RamDisk::new(initrd_base as usize, initrd_size as usize));
}
