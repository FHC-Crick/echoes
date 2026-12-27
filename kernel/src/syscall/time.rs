use crate::dev::timer::rtc;
use super::SyscallFrame;
use crate::task::Context;

#[repr(C)]
pub struct TimeVal {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

#[repr(C)]
pub struct TimeSpec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

pub(super) fn sys_gettimeofday(tv: *mut TimeVal, _tz: *mut ()) -> isize {
    if tv.is_null() {
        return 0;
    }
    let (tv_sec, tv_usec) = rtc::timeval();
    unsafe {
        (*tv).tv_sec = tv_sec;
        (*tv).tv_usec = tv_usec;
    }
    0
}

/// Linux `nanosleep`. `rem` is unused: this kernel has no signals, so the sleep
/// always runs to completion. Wakeups are checked on each PIT tick (~10 ms).
pub(super) fn sys_nanosleep(frame: &SyscallFrame, req: *const TimeSpec, _rem: *mut TimeSpec) -> isize {
    if req.is_null() {
        return -14; // -EFAULT
    }
    let spec = unsafe { &*req };
    if spec.tv_sec < 0 || spec.tv_nsec < 0 || spec.tv_nsec >= 1_000_000_000 {
        return -22; // -EINVAL
    }
    let ns = spec.tv_sec as u64 * 1_000_000_000 + spec.tv_nsec as u64;
    if ns == 0 {
        return 0;
    }
    crate::task::sleep(context_from_syscall(frame), ns)
}

fn context_from_syscall(frame: &SyscallFrame) -> Context {
    Context {
        r15: frame.r15,
        r14: frame.r14,
        r13: frame.r13,
        r12: frame.r12,
        rbp: frame.rbp,
        rbx: frame.rbx,
        rax: 0,
        rdi: frame.rdi,
        rsi: frame.rsi,
        rdx: frame.rdx,
        r10: frame.r10,
        r8: frame.r8,
        r9: frame.r9,
        rip: frame.rip,
        cs: frame.cs,
        rflags: frame.rflags,
        rsp: frame.rsp,
        ss: frame.ss,
    }
}
