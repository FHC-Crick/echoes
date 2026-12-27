//! PIT channel 0 at 100 Hz. IRQ0 increments `jiffies`.

use core::sync::atomic::{AtomicU64, Ordering};

use x86_64::instructions::port::Port;

pub const PIT_OSC_HZ: u64 = 1_193_182;
pub const HZ: u32 = 100;

static JIFFIES: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    let divisor = (PIT_OSC_HZ / u64::from(HZ)) as u16;
    let mut cmd: Port<u8> = Port::new(0x43);
    let mut data: Port<u8> = Port::new(0x40);
    unsafe {
        // Channel 0, lobyte/hibyte, mode 3 (square wave), binary.
        cmd.write(0x36);
        data.write(divisor as u8);
        data.write((divisor >> 8) as u8);
    }
    log::info!("pit: {HZ} Hz");
}

pub fn on_interrupt() {
    JIFFIES.fetch_add(1, Ordering::Relaxed);
}

#[allow(dead_code)]
pub fn jiffies() -> u64 {
    JIFFIES.load(Ordering::Relaxed)
}
