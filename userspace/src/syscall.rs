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
