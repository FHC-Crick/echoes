use bootloader_api::info::MemoryRegionKind;

use crate::BOOTINFO;

pub mod framealloc;
pub mod heap;
pub mod paging;

pub const PHYS_MEM_OFFSET: u64 = 0xffff_8000_0000_0000;

pub fn init() {
    print_mem_info();
    framealloc::init();
    paging::smoke_test();
    heap::init();
}

fn print_mem_info() {
    let bootinfo = BOOTINFO.get().unwrap();
    let mut usable_mem = 0;
    for region in bootinfo.memory_regions.iter() {
        if region.kind == MemoryRegionKind::Usable {
            usable_mem += region.end - region.start;
        }
    }
    log::info!("usable memory: {} MiB", usable_mem / (1024 * 1024));
}
