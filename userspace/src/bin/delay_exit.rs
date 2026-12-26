#![no_std]
#![no_main]

use core::panic::PanicInfo;

use userspace::{entry, print, println, syscall::_exit};

entry!();

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn user_main() -> ! {
    print!("Delay some time...");
    for _ in 0..1_0000_0000 {}
    println!("Done.");
    _exit(0);
}
