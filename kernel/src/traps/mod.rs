//! GDT, IDT, TSS, and the 8259 PIC.
//!
//! GDT order is load-bearing: `syscall` STAR wants kernel CS and CS+8 as SS.
//! User CS/SS are stored separately because we return with `iretq`, not `sysret`.

use x86_64::{
    VirtAddr,
    instructions::tables::load_tss,
    registers::segmentation::{CS, DS, ES, FS, GS, SS, Segment},
    structures::{
        gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector},
        idt::InterruptDescriptorTable,
        tss::TaskStateSegment,
    },
};
mod exceptions;
mod interrupts;
mod pic;

#[derive(Debug)]
#[repr(u8)]
pub enum IrqNums {
    /// PIC1 offset 32 + IRQ0 (PIT).
    Timer = 32,
    /// PIC1 offset 32 + IRQ4 (COM1).
    Com1 = 36,
}

pub const DOUBLE_FAULT_STACK_IDX: usize = 0;
pub const DOUBLE_FAULT_STACK_SIZE: usize = 1024 * 16;
static mut DOUBLE_FAULT_STACK: [u8; DOUBLE_FAULT_STACK_SIZE] = [0; DOUBLE_FAULT_STACK_SIZE];

static TSS: spin::LazyLock<TaskStateSegment> = spin::LazyLock::new(|| {
    let mut tss = TaskStateSegment::new();
    tss.interrupt_stack_table[DOUBLE_FAULT_STACK_IDX] = {
        let start = VirtAddr::from_ptr(&raw const DOUBLE_FAULT_STACK);
        start + DOUBLE_FAULT_STACK_SIZE as u64
    };
    tss
});

static IDT: spin::LazyLock<InterruptDescriptorTable> = spin::LazyLock::new(|| {
    let mut idt = InterruptDescriptorTable::new();
    idt.breakpoint.set_handler_fn(exceptions::on_breakpoint);
    idt.page_fault.set_handler_fn(exceptions::on_page_fault);
    idt.general_protection_fault
        .set_handler_fn(exceptions::on_general_protection_fault);
    unsafe {
        idt.double_fault
            .set_handler_fn(exceptions::on_double_fault)
            .set_stack_index(DOUBLE_FAULT_STACK_IDX as u16)
    };

    unsafe {
        idt[IrqNums::Timer as u8]
            .set_handler_addr(VirtAddr::new(interrupts::pit_entry as *const () as u64));
    }
    idt[IrqNums::Com1 as u8].set_handler_fn(interrupts::on_com1_interrupt);

    idt
});

// Order matters: syscall/sysret need code/data selectors 8 bytes apart.
static GDT: spin::LazyLock<(GlobalDescriptorTable, [SegmentSelector; 5])> =
    spin::LazyLock::new(|| {
        let mut gdt = GlobalDescriptorTable::new();
        let kcode = gdt.append(Descriptor::kernel_code_segment());
        let kdata = gdt.append(Descriptor::kernel_data_segment());
        let tss = gdt.append(Descriptor::tss_segment(&TSS));
        let udata = gdt.append(Descriptor::user_data_segment());
        let ucode = gdt.append(Descriptor::user_code_segment());
        (gdt, [kcode, kdata, tss, udata, ucode])
    });

pub fn init() {
    GDT.0.load();
    unsafe {
        let [kcode_sel, kdata_sel, tss_sel, _, _] = GDT.1;
        CS::set_reg(kcode_sel);
        DS::set_reg(kdata_sel);
        ES::set_reg(kdata_sel);
        FS::set_reg(kdata_sel);
        GS::set_reg(kdata_sel);
        SS::set_reg(kdata_sel);
        load_tss(tss_sel);
    }
    IDT.load();

    pic::init();
}

pub fn kernel_selectors() -> (SegmentSelector, SegmentSelector) {
    (GDT.1[0], GDT.1[1])
}

/// Returns (user code, user data).
pub fn user_selectors() -> (SegmentSelector, SegmentSelector) {
    (GDT.1[4], GDT.1[3])
}

/// Sets the ring-0 stack used when an exception or interrupt arrives from ring 3.
pub fn set_kernel_stack(top: VirtAddr) {
    // Single-core and only called while no user task is running; the loaded GDT
    // already points at this TSS.
    let tss = &*TSS as *const TaskStateSegment as *mut TaskStateSegment;
    unsafe {
        (*tss).privilege_stack_table[0] = top;
    }
}
