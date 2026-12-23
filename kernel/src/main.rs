#![no_std]
#![no_main]

use bootloader_api::{BootInfo, entry_point};

entry_point!(main);

fn main(_bootinfo: &'static mut BootInfo) -> ! {
    loop {}
}

#[panic_handler]
fn panic_handler(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}