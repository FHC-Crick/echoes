//! First-Ready scheduler. One user binary is mapped at a time; switching
//! reloads the next file into the shared code window and `iretq`s into it.

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use x86_64::VirtAddr;

use crate::fs;
use crate::mem::paging::{USER_CODE_BASE, USER_CODE_SIZE};
use crate::task::{MAX_TASKS, Task, TaskStatus, kernel_stack_top, user_stack_top};

pub(super) static ALL_TASKS: spin::Mutex<heapless::Vec<Task, MAX_TASKS>> =
    spin::Mutex::new(heapless::Vec::new());

static CURRENT_TASK: AtomicUsize = AtomicUsize::new(usize::MAX);

/// RSP of `run_all` after `enter_user_save` pushed callee-saved regs.
/// `resume_kernel` restores that frame when the last task exits.
#[unsafe(no_mangle)]
static KERNEL_RETURN_RSP: AtomicU64 = AtomicU64::new(0);

/// IF set, reserved bit 1 set. User mode starts with interrupts enabled.
const USER_RFLAGS: u64 = 0x202;

pub(super) struct NextTask {
    kernel_stack_top: u64,
    user_rip: u64,
    user_rsp: u64,
    user_rflags: u64,
    user_cs: u64,
    user_ss: u64,
}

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
    /// Later tasks: kernel frame already saved, just `iretq` into the next one.
    fn enter_user(
        kernel_stack_top: u64,
        user_rip: u64,
        user_rsp: u64,
        user_rflags: u64,
        user_cs: u64,
        user_ss: u64,
    ) -> !;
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

    .global enter_user
enter_user:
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
    if let Some(next) = schedule_next() {
        unsafe {
            enter_user_save(
                next.kernel_stack_top,
                next.user_rip,
                next.user_rsp,
                next.user_rflags,
                next.user_cs,
                next.user_ss,
            );
        }
    }
}

/// Mark the running task exited, then `enter_user` into the next one.
/// No nested save: `KERNEL_RETURN_RSP` still points at `run_all`'s frame.
pub(super) fn exit(status: u8) -> ! {
    let current = CURRENT_TASK.load(Ordering::Relaxed);
    {
        let mut tasks = ALL_TASKS.lock();
        if let Some(task) = tasks.get_mut(current) {
            task.status = TaskStatus::Exited(status);
            if let TaskStatus::Exited(code) = &task.status {
                log::info!("task {} exited with status {}", task.pid, *code);
            }
        }
    }
    if let Some(next) = schedule_next() {
        unsafe {
            enter_user(
                next.kernel_stack_top,
                next.user_rip,
                next.user_rsp,
                next.user_rflags,
                next.user_cs,
                next.user_ss,
            )
        }
    } else {
        unsafe { resume_kernel() }
    }
}

/// First Ready task, load its binary into the shared code window, point TSS
/// and syscall stacks at its kernel stack.
fn schedule_next() -> Option<NextTask> {
    let (index, path, size, slot) = {
        let mut tasks = ALL_TASKS.lock();
        let index = tasks
            .iter()
            .position(|task| matches!(task.status, TaskStatus::Ready))?;
        tasks[index].status = TaskStatus::Running;
        let task = &tasks[index];
        (index, task.path.clone(), task.size, task.slot)
    };
    CURRENT_TASK.store(index, Ordering::Relaxed);
    log::info!("running task {}", path);
    load_program(&path, size);
    let ktop = kernel_stack_top(slot);
    crate::traps::set_kernel_stack(VirtAddr::new(ktop));
    crate::syscall::set_kernel_stack_top(ktop);
    let (ucs, uds) = crate::traps::user_selectors();
    Some(NextTask {
        kernel_stack_top: ktop,
        user_rip: USER_CODE_BASE,
        user_rsp: user_stack_top(slot),
        user_rflags: USER_RFLAGS,
        user_cs: ucs.0 as u64,
        user_ss: uds.0 as u64,
    })
}

/// Copy the program into the shared user-code window. Only one binary is
/// mapped at `USER_CODE_BASE` at a time.
fn load_program(path: &str, size: usize) {
    let code =
        unsafe { core::slice::from_raw_parts_mut(USER_CODE_BASE as *mut u8, USER_CODE_SIZE) };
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
