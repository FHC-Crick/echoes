pub struct Printer;

use uart_16550::{Config, Uart16550, Uart16550Tty, backend::PioBackend};

static COM1: spin::LazyLock<spin::Mutex<Uart16550Tty<PioBackend>>> = spin::LazyLock::new(|| {
    // Skip Uart16550Tty::new_port: its loopback self-test fails on QEMU's 16550.
    let mut uart = unsafe { Uart16550::new_port(0x3f8).unwrap() };
    uart.init(Config::DEFAULT).unwrap();
    spin::Mutex::new(Uart16550Tty::from_inner(uart))
});

impl core::fmt::Write for Printer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        COM1.lock().write_str(s)
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let _ = $crate::print::Printer.write_fmt(format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\r\n"));
    ($($arg:tt)*) => ($crate::print!("{}\r\n", format_args!($($arg)*)));
}