#![no_std]
#![no_main]

use core::panic::PanicInfo;

use userspace::{entry, println, syscall::_exit};

entry!();

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn user_main() -> ! {
    println!("Hello world!");
    _exit(0);
}
