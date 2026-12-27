//! TSC, CMOS RTC, and the 100 Hz PIT.

pub mod machine_timer;
pub mod pit;
pub mod rtc;

pub use machine_timer::uptime;

pub fn init() {
    machine_timer::init();
    rtc::init();
    pit::init();
}
