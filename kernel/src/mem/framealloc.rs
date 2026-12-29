use bootloader_api::info::{MemoryRegionKind, MemoryRegions};
use x86_64::{
    PhysAddr, align_up,
    structures::paging::{FrameAllocator, PageSize, PhysFrame, Size4KiB},
};

use crate::BOOTINFO;

pub struct BumpFrameAllocator {
    mem_regions: &'static MemoryRegions,
    next: PhysFrame,
}

impl BumpFrameAllocator {
    pub fn new(mem_regions: &'static MemoryRegions) -> Self {
        Self {
            mem_regions,
            next: PhysFrame::from_pfn(0),
        }
    }
}

// shortcut: never frees; switch to a bitmap/buddy when unmap is needed
unsafe impl FrameAllocator<Size4KiB> for BumpFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame<Size4KiB>> {
        for region in self.mem_regions.iter() {
            if region.kind != MemoryRegionKind::Usable {
                continue;
            }
            let start = align_up(region.start, Size4KiB::SIZE);
            if start >= region.end {
                continue;
            }
            let first = PhysFrame::containing_address(PhysAddr::new(start));
            let last = PhysFrame::containing_address(PhysAddr::new(region.end - 1));
            let frame = core::cmp::max(self.next, first);
            if frame <= last {
                self.next = frame + 1;
                return Some(frame);
            }
        }
        None
    }
}

pub(super) static FRAME_ALLOCATOR: spin::Mutex<Option<BumpFrameAllocator>> = spin::Mutex::new(None);

pub fn init() {
    *FRAME_ALLOCATOR.lock() = Some(BumpFrameAllocator::new(
        &BOOTINFO.get().unwrap().memory_regions,
    ));
}
