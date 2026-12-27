//! CMOS RTC (ports 0x70/0x71).

use core::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use x86_64::instructions::port::Port;

use super::machine_timer;

const CMOS_ADDR: u16 = 0x70;
const CMOS_DATA: u16 = 0x71;

const REG_SEC: u8 = 0x00;
const REG_MIN: u8 = 0x02;
const REG_HOUR: u8 = 0x04;
const REG_DAY: u8 = 0x07;
const REG_MONTH: u8 = 0x08;
const REG_YEAR: u8 = 0x09;
const REG_STATUS_A: u8 = 0x0a;
const REG_STATUS_B: u8 = 0x0b;
const REG_CENTURY: u8 = 0x32;

const UIP: u8 = 1 << 7;
const STATUS_B_24H: u8 = 1 << 1;
const STATUS_B_BINARY: u8 = 1 << 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

static BASE_UNIX: AtomicI64 = AtomicI64::new(0);
static BASE_TICKS: AtomicU64 = AtomicU64::new(0);

pub fn init() {
    let wall = now();
    BASE_UNIX.store(unix_secs(&wall), Ordering::Relaxed);
    BASE_TICKS.store(machine_timer::ticks(), Ordering::Relaxed);
    log::info!("rtc: {:?}", wall);
}

/// Wall clock as `(tv_sec, tv_usec)`, RTC seconds plus TSC since `init`.
pub fn timeval() -> (i64, i64) {
    let elapsed = machine_timer::ticks_to_duration(
        machine_timer::ticks().saturating_sub(BASE_TICKS.load(Ordering::Relaxed)),
    );
    (
        BASE_UNIX.load(Ordering::Relaxed) + elapsed.as_secs() as i64,
        i64::from(elapsed.subsec_micros()),
    )
}

fn unix_secs(t: &WallTime) -> i64 {
    days_from_civil(i32::from(t.year), u32::from(t.month), u32::from(t.day)) * 86400
        + i64::from(t.hour) * 3600
        + i64::from(t.minute) * 60
        + i64::from(t.second)
}

/// Civil date → days since Unix epoch. Howard Hinnant.
fn days_from_civil(mut y: i32, m: u32, d: u32) -> i64 {
    y -= (m <= 2) as i32;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400) as u32;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    i64::from(era) * 146097 + i64::from(doe) - 719468
}

/// Current wall-clock time from the RTC. Waits out an in-progress update.
pub fn now() -> WallTime {
    loop {
        let a = read_stable();
        let b = read_stable();
        if a == b {
            return decode(a);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Raw {
    sec: u8,
    min: u8,
    hour: u8,
    day: u8,
    month: u8,
    year: u8,
    century: u8,
    status_b: u8,
}

fn read_stable() -> Raw {
    while cmos_read(REG_STATUS_A) & UIP != 0 {
        core::hint::spin_loop();
    }
    Raw {
        sec: cmos_read(REG_SEC),
        min: cmos_read(REG_MIN),
        hour: cmos_read(REG_HOUR),
        day: cmos_read(REG_DAY),
        month: cmos_read(REG_MONTH),
        year: cmos_read(REG_YEAR),
        century: cmos_read(REG_CENTURY),
        status_b: cmos_read(REG_STATUS_B),
    }
}

fn decode(raw: Raw) -> WallTime {
    let bcd = raw.status_b & STATUS_B_BINARY == 0;
    let conv = |v: u8| if bcd { bcd_to_bin(v) } else { v };

    let mut hour = raw.hour;
    if raw.status_b & STATUS_B_24H == 0 {
        let pm = hour & 0x80 != 0;
        hour = conv(hour & 0x7f);
        if pm && hour != 12 {
            hour += 12;
        }
        if !pm && hour == 12 {
            hour = 0;
        }
    } else {
        hour = conv(hour);
    }

    let year = conv(raw.year) as u16;
    let century = conv(raw.century) as u16;
    let year = if (1..=99).contains(&century) {
        century * 100 + year
    } else {
        2000 + year
    };

    WallTime {
        year,
        month: conv(raw.month),
        day: conv(raw.day),
        hour,
        minute: conv(raw.min),
        second: conv(raw.sec),
    }
}

fn bcd_to_bin(v: u8) -> u8 {
    (v & 0x0f) + (v >> 4) * 10
}

fn cmos_read(reg: u8) -> u8 {
    let mut addr: Port<u8> = Port::new(CMOS_ADDR);
    let mut data: Port<u8> = Port::new(CMOS_DATA);
    unsafe {
        // Bit 7 disables NMI for the duration of the access.
        addr.write(reg | 0x80);
        data.read()
    }
}
