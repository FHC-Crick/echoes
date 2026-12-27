use x86_64::PrivilegeLevel;
use x86_64::structures::idt::{InterruptStackFrame, PageFaultErrorCode};

pub extern "x86-interrupt" fn on_breakpoint(frame: InterruptStackFrame) {
    log::info!("on_breakpoint(): {:?}", frame);
}

pub extern "x86-interrupt" fn on_page_fault(
    frame: InterruptStackFrame,
    error_code: PageFaultErrorCode,
) {
    if frame.code_segment.rpl() == PrivilegeLevel::Ring3 {
        // 139 = 128 + SIGSEGV, same convention as Linux.
        crate::task::exit(139);
    }
    log::error!("on_page_fault(): {:?} {:?}", error_code, frame);
    todo!("kernel page fault not handled!");
}

pub extern "x86-interrupt" fn on_general_protection_fault(
    frame: InterruptStackFrame,
    error_code: u64,
) {
    if frame.code_segment.rpl() == PrivilegeLevel::Ring3 {
        crate::task::exit(139);
    }
    log::error!(
        "on_general_protection_fault(): {:#x} {:?}",
        error_code,
        frame
    );
    todo!("kernel general protection fault not handled!");
}

pub extern "x86-interrupt" fn on_double_fault(frame: InterruptStackFrame, _err_code: u64) -> ! {
    log::error!("on_double_fault(): {:?}", frame);
    panic!("double fault occurred, giving up.");
}
