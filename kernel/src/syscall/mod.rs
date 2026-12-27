//! `syscall` instruction entry. We switch to the per-task kernel stack, build an
//! `iretq` frame, dispatch, then return with `iretq` (not `sysret`).
//!
//! Linux numbers: `write` = 1, `nanosleep` = 35, `exit` = 60, `gettimeofday` = 96.
//! Unknown nr returns `-ENOSYS` (-39).

mod io;
mod sched;
mod time;

use core::sync::atomic::{AtomicU64, Ordering};

use x86_64::VirtAddr;
use x86_64::registers::model_specific::{Efer, EferFlags, LStar, SFMask, Star};
use x86_64::registers::rflags::RFlags;

#[unsafe(no_mangle)]
static USER_CS: AtomicU64 = AtomicU64::new(0);
#[unsafe(no_mangle)]
static USER_SS: AtomicU64 = AtomicU64::new(0);
#[unsafe(no_mangle)]
static USER_RSP_TMP: AtomicU64 = AtomicU64::new(0);
#[unsafe(no_mangle)]
static SYSCALL_KERNEL_STACK_TOP: AtomicU64 = AtomicU64::new(0);

/// Layout matches `syscall_entry` pushes, lowest address first.
#[repr(C)]
pub struct SyscallFrame {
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

unsafe extern "C" {
    fn syscall_entry();
}

// `syscall` leaves user RIP in RCX and RFLAGS in R11. We stash user RSP, switch
// stacks, then push SS/RSP/RFLAGS/CS/RIP so `iretq` can resume the caller.
core::arch::global_asm!(
    r#"
    .text
    .global syscall_entry
syscall_entry:
    mov qword ptr [rip + {tmp}], rsp
    mov rsp, qword ptr [rip + {stack_top}]
    push qword ptr [rip + {user_ss}]
    push qword ptr [rip + {tmp}]
    push r11
    push qword ptr [rip + {user_cs}]
    push rcx
    push r9
    push r8
    push r10
    push rdx
    push rsi
    push rdi
    push rax
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rdi, rsp
    call syscall_dispatch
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
    "#,
    tmp = sym USER_RSP_TMP,
    stack_top = sym SYSCALL_KERNEL_STACK_TOP,
    user_cs = sym USER_CS,
    user_ss = sym USER_SS,
);

#[unsafe(no_mangle)]
extern "C" fn syscall_dispatch(frame: &mut SyscallFrame) {
    let nr = frame.rax as usize;
    let args = [
        frame.rdi as usize,
        frame.rsi as usize,
        frame.rdx as usize,
        frame.r10 as usize,
        frame.r8 as usize,
        frame.r9 as usize,
    ];
    let ret = syscall(nr, args, frame);
    frame.rax = ret as u64;
}

const SYS_WRITE: usize = 1;
const SYS_NANOSLEEP: usize = 35;
const SYS_EXIT: usize = 60;
const SYS_GETTIMEOFDAY: usize = 96;

/// Syscall dispatcher.
fn syscall(nr: usize, args: [usize; 6], frame: &SyscallFrame) -> isize {
    match nr {
        SYS_WRITE => io::sys_write(args[0], args[1] as *const u8, args[2]),
        SYS_NANOSLEEP => {
            time::sys_nanosleep(frame, args[0] as *const time::TimeSpec, args[1] as *mut time::TimeSpec)
        }
        SYS_EXIT => sched::sys_exit(args[0] as u8),
        SYS_GETTIMEOFDAY => time::sys_gettimeofday(args[0] as *mut time::TimeVal, args[1] as *mut ()),
        _ => -39,
    }
}

pub fn set_kernel_stack_top(top: u64) {
    SYSCALL_KERNEL_STACK_TOP.store(top, Ordering::Relaxed);
}

pub fn init() {
    let (kcode, kdata) = crate::traps::kernel_selectors();
    let (ucode, udata) = crate::traps::user_selectors();
    USER_CS.store(ucode.0 as u64, Ordering::Relaxed);
    USER_SS.store(udata.0 as u64, Ordering::Relaxed);

    unsafe {
        Efer::update(|flags| flags.insert(EferFlags::SYSTEM_CALL_EXTENSIONS));
        Star::write(ucode, udata, kcode, kdata).expect("invalid syscall segment selectors");
        LStar::write(VirtAddr::new(syscall_entry as *const () as u64));
        // Clear IF on entry; `iretq` restores the user's RFLAGS (and IF).
        SFMask::write(RFlags::INTERRUPT_FLAG);
    }
}
