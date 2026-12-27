use x86_64::structures::idt::InterruptStackFrame;

use crate::{
    dev::timer::pit,
    dev::uart::{COM1, COM1_RX_BUF},
    traps::pic::PICS,
};

pub extern "x86-interrupt" fn on_pit_interrupt(_frame: InterruptStackFrame) {
    pit::on_interrupt();
    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(super::IrqNums::Timer as u8);
    }
}

pub extern "x86-interrupt" fn on_com1_interrupt(_frame: InterruptStackFrame) {
    let mut buffer = [0u8];
    COM1.lock().inner_mut().receive_bytes(&mut buffer);
    let _ = COM1_RX_BUF.lock().push_back(buffer[0]);

    unsafe {
        // PIC will not deliver the next IRQ until it sees EOI.
        PICS.lock()
            .notify_end_of_interrupt(super::IrqNums::Com1 as u8);
    }
}
