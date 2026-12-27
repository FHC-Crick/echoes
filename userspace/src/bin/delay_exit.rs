#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::ptr;

use userspace::{
    entry, print, println,
    syscall::{nanosleep, TimeSpec, _exit},
};

entry!();

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn user_main() -> ! {
    print!("Delay some time...");
    let req = TimeSpec {
        tv_sec: 1,
        tv_nsec: 0,
    };
    nanosleep(&req, ptr::null_mut());
    println!("Done.");
    _exit(0);
}
