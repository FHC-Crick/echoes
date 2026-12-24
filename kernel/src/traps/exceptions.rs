
use x86_64::structures::idt::InterruptStackFrame;

pub extern "x86-interrupt" fn on_breakpoint(frame: InterruptStackFrame) {
    log::info!("on_breakpoint(): {:?}", frame);
}

pub extern "x86-interrupt" fn on_double_fault(frame: InterruptStackFrame, _err_code: u64) -> ! {
    log::error!("on_double_fault(): {:?}", frame);
    panic!("double fault occurred, giving up.");
}