use log::LevelFilter;

use crate::println;


struct Logger;

static LOGGER: Logger = Logger;

impl log::Log for Logger  {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        match record.module_path() {
            Some(mp) => println!("[{}] {}: {}", record.level(), mp, record.args()),
            None => println!("[{}] {}", record.level(), record.args()),
        }
    }

    fn flush(&self) {
        
    }
}

pub fn init() {
    let _ = log::set_logger(&LOGGER)
                .map(|()| log::set_max_level(LevelFilter::Info));
}