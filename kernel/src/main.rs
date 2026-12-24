#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use bootloader_api::{BootInfo, entry_point};

mod print;
mod logger;
mod traps;

entry_point!(main);

fn main(bootinfo: &'static mut BootInfo) -> ! {
    logger::init();
    log::info!("{:?}", bootinfo);
    traps::init();

    println!("DF test: recursive sum: ");
    fn recursive_sum(n: usize) -> usize {
        if n == 0 { 0 } else { n + recursive_sum(n - 1) }
    }
    println!("{}", recursive_sum(10000));

    log::info!("It did not crash! \\(^o^)/");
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
