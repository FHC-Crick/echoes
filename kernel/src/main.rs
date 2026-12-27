//! Higher-half x86_64 kernel. User programs live in the lower half, come from
//! the cpio initrd, and run cooperatively until each calls `exit`.
//!
//! Address map (set in `BOOTLOADER_CONFIG`, consumed by paging/sched):
//! - `0x0040_0000` user code (one shared window, overwritten on each switch)
//! - `0x0100_0000` user stacks (16KiB slot per task)
//! - `0xffff_8000_0000_0000` physical memory + bootloader dynamic mappings
//! - `0xffff_c000_0000_0000` kernel stack
//! - `0xffff_ffff_0000_0000` kernel image

#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use bootloader_api::config::{BootloaderConfig, Mapping};
use bootloader_api::{BootInfo, entry_point};
use x86_64::instructions::interrupts::without_interrupts;

use crate::dev::uart::COM1_RX_BUF;

mod boot;
mod dev;
mod fs;
mod logger;
mod mem;
mod print;
mod syscall;
mod task;
mod traps;

static BOOTLOADER_CONFIG: BootloaderConfig = {
    let mut config = BootloaderConfig::new_default();
    // Needed so the kernel can walk and update page tables for user mappings.
    config.mappings.physical_memory = Some(Mapping::FixedAddress(0xffff_8000_0000_0000));
    config.mappings.kernel_base = Mapping::FixedAddress(0xffff_ffff_0000_0000);
    config.mappings.kernel_stack = Mapping::FixedAddress(0xffff_c000_0000_0000);
    // Keep bootloader-provided dynamic mappings (boot info, framebuffer, ramdisk) in the
    // higher half as well; the lower half is reserved for user space.
    config.mappings.dynamic_range_start = Some(0xffff_8000_0000_0000);
    config
};

entry_point!(main, config = &BOOTLOADER_CONFIG);

fn main(bootinfo: &'static mut BootInfo) -> ! {
    boot::init(bootinfo);
    logger::init();
    dev::uart::init();
    dev::timer::init();
    dev::block::ramdisk::init();
    log::info!("{:?}", bootinfo);
    traps::init();
    syscall::init();
    fs::init();
    task::init();

    x86_64::instructions::interrupts::enable();

    task::run_all();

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
