#![no_std]
#![no_main]

use bootloader_api::{BootInfo, entry_point};

mod print;
mod logger;

entry_point!(main);

fn main(bootinfo: &'static mut BootInfo) -> ! {
    logger::init();
    log::info!("{:?}", bootinfo);
    loop {}
}

#[panic_handler]
fn panic_handler(info: &core::panic::PanicInfo) -> ! {
    println!("{}", info);

    // Forcing a CPU reboot by triggering a triple fault. 
    // QEMU runner added the `--no-reboot` option, so it exits immediately.
    let null_idt = [0u8; 10];
    unsafe {
        core::arch::asm!("lidt [{}]", "int3", in(reg) &null_idt, options(noreturn));
    }
}
