#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use bootloader_api::{BootInfo, BootloaderConfig, config::Mapping, entry_point};
use x86_64::instructions::interrupts::without_interrupts;

use crate::dev::uart::COM1_RX_BUF;

extern crate alloc;

mod dev;
mod logger;
mod mem;
mod print;
mod sync;
mod traps;

pub(crate) static BOOTINFO: spin::Once<&'static BootInfo> = spin::Once::new();

static CONFIG: BootloaderConfig = {
    let mut conf = BootloaderConfig::new_default();
    conf.kernel_stack_size = 64 * 1024;
    conf.mappings.physical_memory = Some(Mapping::FixedAddress(0xffff_8000_0000_0000));
    conf.mappings.kernel_stack = Mapping::FixedAddress(0xffff_c000_0000_0000);
    conf.mappings.kernel_base = Mapping::FixedAddress(0xffff_ffff_8000_0000);
    // Keep Dynamic mappings (boot_info, framebuffer) out of the low half.
    conf.mappings.dynamic_range_start = Some(0xffff_8000_0000_0000);
    conf
};

entry_point!(main, config = &CONFIG);

fn main(bootinfo: &'static mut BootInfo) -> ! {
    logger::init();
    if let Some(fb) = bootinfo.framebuffer.take() {
        dev::framebuffer::init(fb);
    }
    BOOTINFO.call_once(|| bootinfo);
    dev::uart::init();
    log::info!("{:#?}", BOOTINFO.get().unwrap());
    mem::init();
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
