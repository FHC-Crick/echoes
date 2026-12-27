//! Round-robin scheduler. Each task has its own code window; the PIT IRQ
//! saves the user `Context` and `iretq`s into the next Ready task.

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use x86_64::VirtAddr;

use crate::fs;
use crate::mem::paging::{USER_CODE_SIZE, user_code_base};
use crate::task::{Context, MAX_TASKS, Task, TaskStatus, kernel_stack_top, user_stack_top};

pub(super) static ALL_TASKS: spin::Mutex<heapless::Vec<Task, MAX_TASKS>> =
    spin::Mutex::new(heapless::Vec::new());

static CURRENT_TASK: AtomicUsize = AtomicUsize::new(usize::MAX);

/// RSP of `run_all` after `enter_user_save` pushed callee-saved regs.
/// `resume_kernel` restores that frame when the last task exits.
#[unsafe(no_mangle)]
static KERNEL_RETURN_RSP: AtomicU64 = AtomicU64::new(0);

/// IF set, reserved bit 1 set. User mode starts with interrupts enabled.
const USER_RFLAGS: u64 = 0x202;

unsafe extern "C" {
    /// First entry from `run_all`: save kernel regs, then drop into ring 3.
    fn enter_user_save(
        kernel_stack_top: u64,
        user_rip: u64,
        user_rsp: u64,
        user_rflags: u64,
        user_cs: u64,
        user_ss: u64,
    );
    fn restore_context(ctx: *const Context) -> !;
    fn resume_kernel() -> !;
}

// SysV args: rdi=kstack, rsi=RIP, rdx=RSP, rcx=RFLAGS, r8=CS, r9=SS.
// `iretq` pops RIP, CS, RFLAGS, RSP, SS — pushed in reverse below.
core::arch::global_asm!(
    r#"
    .text
    .global enter_user_save
enter_user_save:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    pushfq
    mov qword ptr [rip + {ret_rsp}], rsp
    mov rsp, rdi
    push r9
    push rdx
    push rcx
    push r8
    push rsi
    mov ax, r9w
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    xor eax, eax
    xor ebx, ebx
    xor ecx, ecx
    xor edx, edx
    xor esi, esi
    xor edi, edi
    xor ebp, ebp
    xor r8d, r8d
    xor r9d, r9d
    xor r10d, r10d
    xor r11d, r11d
    xor r12d, r12d
    xor r13d, r13d
    xor r14d, r14d
    xor r15d, r15d
    iretq

    .global restore_context
restore_context:
    mov rsp, rdi
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    pop rax
    pop rdi
    pop rsi
    pop rdx
    pop r10
    pop r8
    pop r9
    iretq

    .global resume_kernel
resume_kernel:
    mov rsp, qword ptr [rip + {ret_rsp}]
    mov ax, 0x10
    mov ds, ax
    mov es, ax
    mov fs, ax
    mov gs, ax
    popfq
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
    "#,
    ret_rsp = sym KERNEL_RETURN_RSP,
);

/// Enter the first Ready task, saving `run_all`'s context for `resume_kernel`.
pub(super) fn run_all() {
    if let Some((ctx, ktop)) = switch_to_next() {
        unsafe {
            enter_user_save(ktop, ctx.rip, ctx.rsp, ctx.rflags, ctx.cs, ctx.ss);
        }
    }
}

/// Mark the running task exited, then restore the next one.
pub(super) fn exit(status: u8) -> ! {
    let current = CURRENT_TASK.load(Ordering::Relaxed);
    {
        let mut tasks = ALL_TASKS.lock();
        if let Some(task) = tasks.get_mut(current) {
            task.status = TaskStatus::Exited(status);
            log::info!("task {} exited with status {}", task.pid, status);
        }
    }
    if let Some((ctx, _)) = switch_to_next() {
        unsafe { restore_context(&ctx) }
    } else {
        unsafe { resume_kernel() }
    }
}

pub(super) fn sleep(ctx: Context, ns: u64) -> ! {
    let wake_at = crate::dev::timer::machine_timer::uptime_ns().saturating_add(ns);
    let current = CURRENT_TASK.load(Ordering::Relaxed);
    {
        let mut tasks = ALL_TASKS.lock();
        if let Some(task) = tasks.get_mut(current) {
            task.context = ctx;
            task.started = true;
            task.status = TaskStatus::Sleeping(wake_at);
        }
    }
    if let Some((ctx, _)) = switch_to_next() {
        unsafe { restore_context(&ctx) }
    } else {
        unsafe { resume_kernel() }
    }
}

fn wake_sleepers(tasks: &mut heapless::Vec<Task, MAX_TASKS>) {
    let now = crate::dev::timer::machine_timer::uptime_ns();
    for task in tasks.iter_mut() {
        if let TaskStatus::Sleeping(at) = task.status {
            if now >= at {
                task.status = TaskStatus::Ready;
            }
        }
    }
}

/// Save the interrupted user frame and rotate to the next Ready task.
/// Kernel-mode interrupts are left alone. Returns the frame to `iretq`.
pub(crate) fn preempt(frame: &mut Context) -> *mut Context {
    let Some(mut tasks) = ALL_TASKS.try_lock() else {
        return frame;
    };
    wake_sleepers(&mut tasks);
    if frame.cs & 3 == 0 {
        return frame;
    }
    let current = CURRENT_TASK.load(Ordering::Relaxed);
    let n = tasks.len();
    if current >= n {
        return frame;
    }
    tasks[current].context = *frame;
    tasks[current].status = TaskStatus::Ready;

    let Some(next) = pick_from(&tasks, current) else {
        tasks[current].status = TaskStatus::Running;
        return frame;
    };
    if next == current {
        tasks[current].status = TaskStatus::Running;
        return frame;
    }

    let slot = tasks[next].slot;
    let ctx = take_runnable(&mut tasks, next);
    drop(tasks);
    activate(next, slot);
    *frame = ctx;
    frame
}

fn take_runnable(tasks: &mut heapless::Vec<Task, MAX_TASKS>, next: usize) -> Context {
    if !tasks[next].started {
        let ctx = fresh_context(tasks[next].slot);
        tasks[next].started = true;
        tasks[next].context = ctx;
        log::info!("running task {}", tasks[next].path);
    }
    tasks[next].status = TaskStatus::Running;
    tasks[next].context
}

fn pick_from(tasks: &heapless::Vec<Task, MAX_TASKS>, current: usize) -> Option<usize> {
    let n = tasks.len();
    if n == 0 {
        return None;
    }
    let start = if current >= n { 0 } else { (current + 1) % n };
    for i in 0..n {
        let idx = (start + i) % n;
        if matches!(tasks[idx].status, TaskStatus::Ready | TaskStatus::Running) {
            return Some(idx);
        }
    }
    None
}

fn switch_to_next() -> Option<(Context, u64)> {
    loop {
        let current = CURRENT_TASK.load(Ordering::Relaxed);
        let mut tasks = ALL_TASKS.lock();
        wake_sleepers(&mut tasks);
        if let Some(next) = pick_from(&tasks, current) {
            let slot = tasks[next].slot;
            let ctx = take_runnable(&mut tasks, next);
            drop(tasks);
            activate(next, slot);
            return Some((ctx, kernel_stack_top(slot)));
        }
        let sleeping = tasks
            .iter()
            .any(|t| matches!(t.status, TaskStatus::Sleeping(_)));
        drop(tasks);
        if !sleeping {
            return None;
        }
        x86_64::instructions::interrupts::enable();
        x86_64::instructions::hlt();
        x86_64::instructions::interrupts::disable();
    }
}

fn activate(index: usize, slot: usize) {
    CURRENT_TASK.store(index, Ordering::Relaxed);
    let ktop = kernel_stack_top(slot);
    crate::traps::set_kernel_stack(VirtAddr::new(ktop));
    crate::syscall::set_kernel_stack_top(ktop);
}

fn fresh_context(slot: usize) -> Context {
    let (ucs, uds) = crate::traps::user_selectors();
    let mut ctx = Context::zeroed();
    ctx.rip = user_code_base(slot);
    ctx.rsp = user_stack_top(slot);
    ctx.rflags = USER_RFLAGS;
    ctx.cs = u64::from(ucs.0);
    ctx.ss = u64::from(uds.0);
    ctx
}

pub(super) fn load_all() {
    let tasks = ALL_TASKS.lock();
    for task in tasks.iter() {
        load_program(&task.path, task.size, task.slot);
    }
}

fn load_program(path: &str, size: usize, slot: usize) {
    let base = user_code_base(slot);
    let code = unsafe { core::slice::from_raw_parts_mut(base as *mut u8, USER_CODE_SIZE) };
    code.fill(0);
    let file = fs::open(path).expect("failed to open user program");
    let read = fs::read(file, code, 0, size).expect("failed to read user program");
    if read != size {
        log::warn!("short read for {}: {}/{} bytes", path, read, size);
    }
}

pub fn add_task(task: Task) {
    ALL_TASKS.lock().push(task).unwrap();
}
