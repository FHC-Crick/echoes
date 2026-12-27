use x86_64::structures::idt::InterruptStackFrame;

use crate::{
    dev::timer::pit,
    dev::uart::{COM1, COM1_RX_BUF},
    task::{Context, sched},
    traps::pic::PICS,
};

unsafe extern "C" {
    pub(super) fn pit_entry();
}

core::arch::global_asm!(
    r#"
    .text
    .global pit_entry
pit_entry:
    push r9
    push r8
    push r10
    push rdx
    push rsi
    push rdi
    push rax
    push rbx
    push rbp
    push r12
    push r13
    push r14
    push r15
    mov rdi, rsp
    call {dispatch}
    mov rsp, rax
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbp
    pop rbx
    pop rax
    pop rdi
    pop rsi
    pop rdx
    pop r10
    pop r8
    pop r9
    iretq
    "#,
    dispatch = sym pit_dispatch,
);

#[unsafe(no_mangle)]
extern "C" fn pit_dispatch(frame: &mut Context) -> *mut Context {
    pit::on_interrupt();
    unsafe {
        PICS.lock()
            .notify_end_of_interrupt(super::IrqNums::Timer as u8);
    }
    sched::preempt(frame)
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
