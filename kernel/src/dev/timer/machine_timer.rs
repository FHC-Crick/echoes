//! Time Stamp Counter. Pass a delta (`ticks() - start`) to `ticks_to_duration`.
//!
//! Frequency is measured against PIT channel 2 at boot. Channel 0 is the 100 Hz IRQ.

use core::sync::atomic::{AtomicU64, Ordering};
use core::time::Duration;

use x86_64::instructions::port::Port;

use super::pit::PIT_OSC_HZ;

const CALIBRATE_MS: u64 = 50;

static TSC_HZ: AtomicU64 = AtomicU64::new(0);
static TSC_ORIGIN: AtomicU64 = AtomicU64::new(0);

/// Monotonic CPU tick from `rdtsc`.
///
/// `rdtscp` is #UD on QEMU's default cpu, and traps are not installed yet.
pub fn ticks() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

/// Convert a TSC delta to a `Duration` using the boot-calibrated frequency.
pub fn ticks_to_duration(ticks: u64) -> Duration {
    let hz = TSC_HZ.load(Ordering::Relaxed);
    assert!(hz != 0, "timer not initialized");
    let nanos = ticks as u128 * 1_000_000_000 / hz as u128;
    Duration::from_nanos(nanos.min(u64::MAX as u128) as u64)
}

/// Time since `init`. `Duration::ZERO` until the TSC is calibrated.
pub fn uptime() -> Duration {
    if TSC_HZ.load(Ordering::Relaxed) == 0 {
        return Duration::ZERO;
    }
    ticks_to_duration(ticks().saturating_sub(TSC_ORIGIN.load(Ordering::Relaxed)))
}

pub fn uptime_ns() -> u64 {
    let d = uptime();
    d.as_secs().saturating_mul(1_000_000_000) + u64::from(d.subsec_nanos())
}

pub fn init() {
    let origin = ticks();
    let (hz, sample) = calibrate_tsc();
    assert!(
        (100_000_000..=10_000_000_000).contains(&hz),
        "implausible TSC frequency {hz}"
    );
    TSC_HZ.store(hz, Ordering::Relaxed);
    TSC_ORIGIN.store(origin, Ordering::Relaxed);
    log::info!(
        "tsc frequency: {hz} Hz, {} ms sample",
        ticks_to_duration(sample).as_millis()
    );
}

fn calibrate_tsc() -> (u64, u64) {
    let count = (PIT_OSC_HZ * CALIBRATE_MS / 1000) as u16;
    let t0;
    let t1;
    unsafe {
        start_pit2(count);
        t0 = ticks();
        wait_pit2();
        t1 = ticks();
    }
    let sample = t1.saturating_sub(t0);
    (sample * 1000 / CALIBRATE_MS, sample)
}

/// Mode 0 one-shot on PIT channel 2. OUT (port 0x61 bit 5) goes high at terminal count.
unsafe fn start_pit2(count: u16) {
    let mut port61: Port<u8> = Port::new(0x61);
    let mut cmd: Port<u8> = Port::new(0x43);
    let mut data: Port<u8> = Port::new(0x42);

    unsafe {
        let nmi_status = port61.read();
        port61.write((nmi_status & 0xfc) | 0x01);
        cmd.write(0xb0);
        data.write(count as u8);
        data.write((count >> 8) as u8);
    }
}

unsafe fn wait_pit2() {
    let mut port61: Port<u8> = Port::new(0x61);
    while unsafe { port61.read() } & 0x20 == 0 {
        core::hint::spin_loop();
    }
}
