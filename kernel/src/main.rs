#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

use bootloader_api::{BootInfo, entry_point};
use x86_64::instructions::interrupts::without_interrupts;

use crate::dev::uart::COM1_RX_BUF;

mod boot;
mod dev;
mod fs;
mod logger;
mod print;
mod traps;

entry_point!(main);

fn main(bootinfo: &'static mut BootInfo) -> ! {
    boot::init(bootinfo);
    logger::init();
    dev::uart::init();
    dev::block::ramdisk::init(bootinfo);
    log::info!("{:?}", bootinfo);
    traps::init();
    fs::init();

    x86_64::instructions::interrupts::enable();

    let root = fs::open_dir("/").unwrap();
    tree(&root, 0);

    log::info!("It did not crash! \\(^o^)/");
    loop {
        if let Some(b) = without_interrupts(|| COM1_RX_BUF.lock().pop_front()) {
            log::info!("{}", b as char);
        }
    }
}

fn tree(dir: &fs::Dir, depth: usize) {
    let mut children = heapless::Vec::<fs::ShortFileName, 16>::new();
    dir.for_each(|entry, long_name| {
        for _ in 0..depth {
            print!("  ");
        }
        match long_name {
            Some(name) => print!("{}", name),
            None => print!("{}", entry.name),
        }
        if entry.attributes.is_directory() {
            println!(" <DIR>");
        } else {
            println!(" ({} bytes)", entry.size);
        }
        if entry.attributes.is_directory()
            && entry.name != fs::ShortFileName::this_dir()
            && entry.name != fs::ShortFileName::parent_dir()
        {
            let _ = children.push(entry.name);
        }
    })
    .unwrap();
    for name in children {
        let Ok(child) = dir.open_dir(name) else {
            continue;
        };
        tree(&child, depth + 1);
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
