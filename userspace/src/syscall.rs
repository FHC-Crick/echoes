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

pub fn _exit(status: u8) -> ! {
    super::syscall(60, [status as usize, 0, 0, 0, 0, 0]);
    loop {}
}

pub fn write(fd: usize, buf: &[u8], len: usize) -> isize {
    if fd != 1 {
        -39 // -ENOSYS
    } else {
        super::syscall(1, [fd, buf.as_ptr() as usize, len, 0, 0, 0])
    }
}

pub fn gettimeofday(tv: *mut TimeVal, _tz: *mut ()) -> isize {
    super::syscall(96, [tv as usize, _tz as usize, 0, 0, 0, 0])
}

pub fn nanosleep(req: *const TimeSpec, rem: *mut TimeSpec) -> isize {
    super::syscall(35, [req as usize, rem as usize, 0, 0, 0, 0])
}
