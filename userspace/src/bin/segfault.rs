#![no_std]
#![no_main]

use core::panic::PanicInfo;

use userspace::{entry, println, syscall::_exit};

entry!();

#[panic_handler]
fn panic_handler(info: &PanicInfo) -> ! {
    println!("{}", info);
    _exit(1);
}

#[unsafe(no_mangle)]
extern "C" fn user_main() -> ! {
    println!("Triggering SegFault by null pointer dereferencing...");
    unsafe {
        (0 as *const u8).read_volatile();
    }
    unreachable!("User program survived after null pointer dereferencing!");
}
