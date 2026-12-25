#![no_std]
#![no_main]

use core::panic::PanicInfo;

use userspace::{entry, println, syscall::_exit};

entry!();

fn hanoi(layer: usize, from: char, to: char, trampoline: char) {
    if layer == 1 || layer == 0 {
        println!("{}: {} -> {}", 1, from, to);
        return;
    }
    hanoi(layer - 1, from, trampoline, to);
    println!("{}: {} -> {}", layer, from, to);
    hanoi(layer - 1, trampoline, to, from);
}

#[panic_handler]
fn panic_handler(_info: &PanicInfo) -> ! {
    loop {}
}

#[unsafe(no_mangle)]
extern "C" fn user_main() -> ! {
    hanoi(4, 'a', 'c', 'b');
    _exit(0);
}
