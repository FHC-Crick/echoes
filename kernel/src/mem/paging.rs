use bootloader_api::info::MemoryRegionKind;
use x86_64::instructions::tlb;
use x86_64::registers::control::Cr3;
use x86_64::structures::paging::{
    FrameAllocator, Mapper, OffsetPageTable, Page, PageTable, PageTableFlags, PhysFrame, Size4KiB,
    Translate,
};
use x86_64::{PhysAddr, VirtAddr};

use crate::task::user_stack_ptr;

pub const USER_STACK_SIZE: usize = 16 * 1024;
/// Virtual load address of task 0. Task `i` occupies `[BASE + i*SIZE, BASE + (i+1)*SIZE)`.
pub const USER_CODE_BASE: u64 = 0x40_0000;
pub const USER_CODE_SIZE: usize = 0x1_0000;

pub fn user_code_base(slot: usize) -> u64 {
    USER_CODE_BASE + (slot * USER_CODE_SIZE) as u64
}
/// Base of the per-task user stack window. Slot `i` occupies
/// `[BASE + i*SIZE, BASE + (i+1)*SIZE)` and aliases the kernel BSS stack.
pub const USER_STACK_BASE: u64 = 0x100_0000;

/// Hands out 4KiB frames in order from the first usable boot-info region that
/// is at least 2MiB. No free: pages live until reboot.
struct BumpFrameAllocator {
    next: u64,
    end: u64,
}

impl BumpFrameAllocator {
    fn new() -> Self {
        for region in crate::boot::boot_info().memory_regions.iter() {
            if region.kind == MemoryRegionKind::Usable && region.end - region.start >= 0x20_0000 {
                let next = (region.start + 0xFFF) & !0xFFF;
                return Self {
                    next,
                    end: region.end,
                };
            }
        }
        panic!("no usable physical memory for user pages");
    }
}

unsafe impl FrameAllocator<Size4KiB> for BumpFrameAllocator {
    fn allocate_frame(&mut self) -> Option<PhysFrame<Size4KiB>> {
        if self.end - self.next < 0x1000 {
            return None;
        }
        let frame = PhysFrame::containing_address(PhysAddr::new(self.next));
        self.next += 0x1000;
        Some(frame)
    }
}

/// Wipe leftover low-half bootloader maps, then install per-task user code
/// windows and alias each kernel BSS stack into user virtual addresses.
pub fn map_user_memory(task_count: usize) {
    let phys_offset = VirtAddr::new(
        crate::boot::boot_info()
            .physical_memory_offset
            .into_option()
            .expect("physical memory mapping is disabled"),
    );
    let (level_4_frame, _) = Cr3::read();
    let level_4_table_va = phys_offset + level_4_frame.start_address().as_u64();
    let level_4_table = unsafe { &mut *level_4_table_va.as_mut_ptr::<PageTable>() };

    // The bootloader only identity-maps a few low-half pages for its own GDT and
    // context-switch code. The kernel has its own GDT/IDT in the higher half by now,
    // so drop every lower-half mapping before installing the user address space.
    for i in 0..256 {
        level_4_table[i].set_unused();
    }
    tlb::flush_all();

    let mut mapper = unsafe { OffsetPageTable::new(level_4_table, phys_offset) };
    let mut allocator = BumpFrameAllocator::new();

    let code_flags =
        PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::USER_ACCESSIBLE;
    for slot in 0..task_count {
        let base = user_code_base(slot);
        for i in 0..(USER_CODE_SIZE / 4096) {
            let page =
                Page::<Size4KiB>::containing_address(VirtAddr::new(base + (i * 4096) as u64));
            let frame = allocator
                .allocate_frame()
                .expect("out of frames for user code");
            unsafe { mapper.map_to(page, frame, code_flags, &mut allocator) }
                .expect("failed to map user code")
                .flush();
        }
    }

    let stack_flags = code_flags | PageTableFlags::NO_EXECUTE;
    for slot in 0..task_count {
        let kbase = user_stack_ptr(slot) as u64;
        for i in 0..(USER_STACK_SIZE / 4096) {
            let kva = VirtAddr::new(kbase + (i * 4096) as u64);
            let phys = mapper
                .translate_addr(kva)
                .expect("user stack is not mapped");
            let frame = PhysFrame::containing_address(phys);
            let page = Page::<Size4KiB>::containing_address(VirtAddr::new(
                USER_STACK_BASE + (slot * USER_STACK_SIZE + i * 4096) as u64,
            ));
            unsafe { mapper.map_to(page, frame, stack_flags, &mut allocator) }
                .expect("failed to map user stack")
                .flush();
        }
    }
}
