//! Preemptive user tasks loaded from `/bin` on the initrd.
//!
//! Each task owns a pair of stacks: a kernel stack (for syscalls/traps) in BSS,
//! and a user stack that is the same physical pages mapped at `USER_STACK_BASE`.
//! The PIT IRQ switches among Ready tasks.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicU64, Ordering};

use crate::mem::paging::{USER_STACK_BASE, USER_STACK_SIZE, map_user_memory};

pub mod sched;

pub const MAX_TASKS: usize = 10;
pub const KERNEL_STACK_SIZE: usize = 32 * 1024;

static PID_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug)]
#[allow(dead_code)]
pub enum TaskStatus {
    Ready,
    Running,
    /// Blocked until `machine_timer::uptime_ns()` reaches this value.
    Sleeping(u64),
    Exited(u8),
}

/// Saved user state. Layout matches `pit_entry` / `restore_context` pushes.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub r15: u64,
    pub r14: u64,
    pub r13: u64,
    pub r12: u64,
    pub rbp: u64,
    pub rbx: u64,
    pub rax: u64,
    pub rdi: u64,
    pub rsi: u64,
    pub rdx: u64,
    pub r10: u64,
    pub r8: u64,
    pub r9: u64,
    pub rip: u64,
    pub cs: u64,
    pub rflags: u64,
    pub rsp: u64,
    pub ss: u64,
}

impl Context {
    pub(crate) const fn zeroed() -> Self {
        Self {
            r15: 0,
            r14: 0,
            r13: 0,
            r12: 0,
            rbp: 0,
            rbx: 0,
            rax: 0,
            rdi: 0,
            rsi: 0,
            rdx: 0,
            r10: 0,
            r8: 0,
            r9: 0,
            rip: 0,
            cs: 0,
            rflags: 0,
            rsp: 0,
            ss: 0,
        }
    }
}

#[repr(C)]
#[derive(Debug)]
pub struct Task {
    pub(super) pid: u64,
    pub(super) status: TaskStatus,
    pub(super) path: heapless::String<128>,
    pub(super) size: usize,
    /// Index into `USER_STACKS` / `KERNEL_STACKS` and the user-VA stack window.
    pub(super) slot: usize,
    pub(super) started: bool,
    pub(super) context: Context,
}

impl Task {
    pub fn new(path: heapless::String<128>, size: usize, slot: usize) -> Self {
        Self {
            pid: PID_COUNTER.fetch_add(1, Ordering::Relaxed),
            status: TaskStatus::Ready,
            path,
            size,
            slot,
            started: false,
            context: Context::zeroed(),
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

pub(crate) fn user_stack_ptr(slot: usize) -> *mut u8 {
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
    sched::load_all();
}

pub fn run_all() {
    sched::run_all();
}

/// Terminates the current task with the given exit status and switches to the
/// next runnable one (or resumes the kernel when none are left).
pub fn exit(status: u8) -> ! {
    sched::exit(status)
}

/// Block the current task until `ns` nanoseconds of uptime have passed.
pub fn sleep(ctx: Context, ns: u64) -> ! {
    sched::sleep(ctx, ns)
}
