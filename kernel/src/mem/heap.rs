use alloc::boxed::Box;
use linked_list_allocator::LockedHeap;
use x86_64::{VirtAddr, structures::paging::PageTableFlags};

use crate::mem::paging;

pub const HEAP_START: VirtAddr = VirtAddr::new(0xffff_f000_0000_0000);
pub const HEAP_SIZE: usize = 1024 * 1024;

#[global_allocator]
static GLOBAL_ALLOCATOR: LockedHeap = LockedHeap::empty();

pub fn init() {
    paging::map(
        HEAP_START,
        HEAP_START + HEAP_SIZE as u64,
        PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::NO_EXECUTE,
    );
    unsafe {
        GLOBAL_ALLOCATOR
            .lock()
            .init(HEAP_START.as_mut_ptr::<u8>(), HEAP_SIZE);
    }

    smoke_test();
}

fn smoke_test() {
    let a = Box::new(67);
    let b = Box::new(114514);
    assert_eq!(*a, 67);
    assert_eq!(*b, 114514);
    log::info!("heap smoke: a={a} b={b}");
}
