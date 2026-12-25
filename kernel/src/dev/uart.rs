use uart_16550::{Config, Uart16550, Uart16550Tty, backend::PioBackend, spec::registers::IER};

pub static COM1: spin::LazyLock<spin::Mutex<Uart16550Tty<PioBackend>>> =
    spin::LazyLock::new(|| {
        // Skip Uart16550Tty::new_port: its loopback self-test fails on QEMU's 16550.
        let mut uart = unsafe { Uart16550::new_port(0x3f8).unwrap() };
        // Receive-data-ready interrupt routes console input to IRQ4.
        let config = Config {
            interrupts: IER::DATA_READY,
            ..Config::DEFAULT
        };
        uart.init(config).unwrap();
        spin::Mutex::new(Uart16550Tty::from_inner(uart))
    });

pub const COM1_RX_BUF_SIZE: usize = 32;
pub static COM1_RX_BUF: spin::Mutex<heapless::Deque<u8, COM1_RX_BUF_SIZE>> =
    spin::Mutex::new(heapless::Deque::new());

pub fn init() {
    let _ = &*COM1;
}
