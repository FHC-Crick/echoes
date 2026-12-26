pub(super) fn sys_exit(status: u8) -> ! {
    crate::task::exit(status)
}
