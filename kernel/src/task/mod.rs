use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU64, Ordering};

use bootloader_api::info::MemoryRegionKind;
use x86_64::registers::control::Cr3;
use x86_64::structures::paging::{
    FrameAllocator, Mapper, OffsetPageTable, Page, PageTable, PageTableFlags, PhysFrame, Size4KiB,
    Translate,
};
use x86_64::{PhysAddr, VirtAddr};

pub mod sched;

pub const MAX_TASKS: usize = 10;
pub const USER_STACK_SIZE: usize = 16 * 1024;
pub const KERNEL_STACK_SIZE: usize = 32 * 1024;

pub const USER_CODE_BASE: u64 = 0x40_0000;
pub(super) const USER_CODE_SIZE: usize = 0x1_0000;
const USER_STACK_BASE: u64 = 0x100_0000;

static PID_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
pub enum TaskStatus {
    Ready,
    Running,
    Exited(u8),
}

#[repr(C)]
#[derive(Debug)]
pub struct Task {
    pub(super) pid: u64,
    pub(super) status: TaskStatus,
    pub(super) path: heapless::String<128>,
    pub(super) size: usize,
    pub(super) slot: usize,
}

impl Task {
    pub fn new(path: heapless::String<128>, size: usize, slot: usize) -> Self {
        Self {
            pid: PID_COUNTER.fetch_add(1, Ordering::Relaxed),
            status: TaskStatus::Ready,
            path,
            size,
            slot,
        }
    }
}

#[repr(align(4096))]
struct Stack<const N: usize>(UnsafeCell<[u8; N]>);

// Only one core runs at a time and stacks are handed to the CPU one at a time.
unsafe impl<const N: usize> Sync for Stack<N> {}

static USER_STACKS: [Stack<USER_STACK_SIZE>; MAX_TASKS] =
    [const { Stack(UnsafeCell::new([0; USER_STACK_SIZE])) }; MAX_TASKS];
static KERNEL_STACKS: [Stack<KERNEL_STACK_SIZE>; MAX_TASKS] =
    [const { Stack(UnsafeCell::new([0; KERNEL_STACK_SIZE])) }; MAX_TASKS];

fn user_stack_ptr(slot: usize) -> *mut u8 {
    USER_STACKS[slot].0.get() as *mut u8
}

pub(super) fn kernel_stack_top(slot: usize) -> u64 {
    KERNEL_STACKS[slot].0.get() as u64 + KERNEL_STACK_SIZE as u64
}

pub(super) fn user_stack_top(slot: usize) -> u64 {
    USER_STACK_BASE + (slot as u64 + 1) * USER_STACK_SIZE as u64
}

pub fn init() {
    let bin = crate::fs::open("/bin").expect("failed to open /bin");
    let mut slot = 0;
    for entry in crate::fs::read_dir(&bin).expect("failed to read /bin") {
        if entry.is_dir() {
            continue;
        }
        if slot >= MAX_TASKS {
            log::warn!("too many programs in /bin, skipping {}", entry.path());
            continue;
        }
        let mut path = heapless::String::new();
        path.push_str(entry.path()).expect("program path too long");
        sched::add_task(Task::new(path, entry.size() as usize, slot));
        slot += 1;
    }
    log::info!("found {} user programs", slot);
    map_user_memory(slot);
}

pub fn run_all() {
    sched::run_all();
}

/// Terminates the current task with the given exit status and switches to the
/// next runnable one (or resumes the kernel when none are left).
pub fn exit(status: u8) -> ! {
    sched::exit(status)
}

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

fn map_user_memory(task_count: usize) {
    let phys_offset = VirtAddr::new(
        crate::boot::boot_info()
            .physical_memory_offset
            .into_option()
            .expect("physical memory mapping is disabled"),
    );
    let (level_4_frame, _) = Cr3::read();
    let level_4_table_va = phys_offset + level_4_frame.start_address().as_u64();
    let level_4_table = unsafe { &mut *level_4_table_va.as_mut_ptr::<PageTable>() };
    let mut mapper = unsafe { OffsetPageTable::new(level_4_table, phys_offset) };
    let mut allocator = BumpFrameAllocator::new();

    let code_flags =
        PageTableFlags::PRESENT | PageTableFlags::WRITABLE | PageTableFlags::USER_ACCESSIBLE;
    for i in 0..(USER_CODE_SIZE / 4096) {
        let page =
            Page::<Size4KiB>::containing_address(VirtAddr::new(USER_CODE_BASE + (i * 4096) as u64));
        let frame = allocator
            .allocate_frame()
            .expect("out of frames for user code");
        unsafe { mapper.map_to(page, frame, code_flags, &mut allocator) }
            .expect("failed to map user code")
            .flush();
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
