use crate::dev::timer::rtc;

#[repr(C)]
pub struct TimeVal {
    pub tv_sec: i64,
    pub tv_usec: i64,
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
