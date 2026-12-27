use core::fmt::Write;

use crate::dev::uart::COM1;

pub(super) fn sys_write(fd: usize, buf: *const u8, size: usize) -> isize {
    if fd != 1 {
        return -39; // -ENOSYS: only stdout is wired to COM1.
    }
    if size == 0 {
        return 0;
    }
    let slice = unsafe { core::slice::from_raw_parts(buf, size) };
    match core::str::from_utf8(slice) {
        Ok(s) => {
            let _ = COM1.lock().write_str(s);
        }
        Err(_) => {
            for &b in slice {
                let mut tmp = [0u8; 4];
                let s = char::from(b).encode_utf8(&mut tmp);
                let _ = COM1.lock().write_str(s);
            }
        }
    }
    size as isize
}
