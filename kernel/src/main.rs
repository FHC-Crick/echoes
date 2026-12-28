#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use bootloader_api::{BootInfo, entry_point};
use x86_64::instructions::interrupts::without_interrupts;

use crate::dev::uart::COM1_RX_BUF;

mod dev;
mod logger;
mod print;
mod sync;
mod traps;

pub(crate) static BOOTINFO: spin::Once<&'static BootInfo> = spin::Once::new();

entry_point!(main);

fn main(bootinfo: &'static mut BootInfo) -> ! {
    logger::init();
    if let Some(fb) = bootinfo.framebuffer.take() {
        dev::framebuffer::init(fb);
    }
    BOOTINFO.call_once(|| bootinfo);
    dev::uart::init();
    log::info!("{:#?}", BOOTINFO.get().unwrap());
    traps::init();

    x86_64::instructions::interrupts::enable();

    log::info!("It did not crash! \\(^o^)/");
    loop {
        if let Some(b) = without_interrupts(|| COM1_RX_BUF.lock().pop_front()) {
            log::info!("{}", b as char);
        }
    }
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
