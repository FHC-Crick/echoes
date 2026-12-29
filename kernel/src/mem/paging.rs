use x86_64::{
    VirtAddr,
    instructions::tlb,
    registers::control::Cr3,
    structures::paging::{
        FrameAllocator, Mapper, OffsetPageTable, Page, PageSize, PageTable, PageTableFlags,
        PhysFrame, Size4KiB,
    },
};

use crate::mem::{PHYS_MEM_OFFSET, framealloc::FRAME_ALLOCATOR};

unsafe fn frame_to_page_table(pf: PhysFrame) -> &'static mut PageTable {
    let va = VirtAddr::new(pf.start_address().as_u64() + PHYS_MEM_OFFSET);
    unsafe { &mut *va.as_mut_ptr::<PageTable>() }
}

fn root_page_table() -> &'static mut PageTable {
    let (root, _) = Cr3::read();
    unsafe { frame_to_page_table(root) }
}

/// Map `[va_start, va_end)` to freshly allocated frames.
pub fn map(va_start: VirtAddr, va_end: VirtAddr, flags: PageTableFlags) {
    assert!(
        va_start < va_end,
        "empty map range {va_start:?}..{va_end:?}"
    );
    let mut pt = unsafe { OffsetPageTable::new(root_page_table(), VirtAddr::new(PHYS_MEM_OFFSET)) };
    let start = Page::<Size4KiB>::containing_address(va_start);
    let end = Page::<Size4KiB>::containing_address(va_end - 1u64);
    let mut fa_guard = FRAME_ALLOCATOR.lock();
    let fa = fa_guard.as_mut().expect("frame allocator not init'ed");
    for page in Page::range_inclusive(start, end) {
        let frame = fa.allocate_frame().expect("out of frames");
        unsafe {
            pt.map_to(page, frame, flags, fa)
                .expect("map_to failed")
                .ignore();
        }
    }
    tlb::flush_all();
    log::info!("map {va_start:?}..{va_end:?}");
}

pub(super) fn smoke_test() {
    let some_va = VirtAddr::new(0x400000);
    map(
        some_va,
        some_va + Size4KiB::SIZE,
        PageTableFlags::PRESENT | PageTableFlags::WRITABLE,
    );
    unsafe {
        some_va.as_mut_ptr::<u64>().write_volatile(114514);
        let r = some_va.as_ptr::<u64>().read_volatile();
        assert_eq!(r, 114514);
        log::info!("wrote {r} to {some_va:?}");
    }
}
