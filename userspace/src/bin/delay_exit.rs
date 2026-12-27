#![no_std]
#![no_main]

use core::panic::PanicInfo;
use core::ptr;

use userspace::{
    entry, print, println,
    syscall::{gettimeofday, TimeVal, _exit},
};

entry!();

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    loop {}
}

fn now() -> TimeVal {
    let mut tv = TimeVal {
        tv_sec: 0,
        tv_usec: 0,
    };
    gettimeofday(&mut tv, ptr::null_mut());
    tv
}

#[unsafe(no_mangle)]
extern "C" fn user_main() -> ! {
    print!("Delay some time...");
    let start = now();
    loop {
        let t = now();
        let usec = (t.tv_sec - start.tv_sec) * 1_000_000 + (t.tv_usec - start.tv_usec);
        if usec >= 1_000_000 {
            break;
        }
    }
    println!("Done.");
    _exit(0);
}
