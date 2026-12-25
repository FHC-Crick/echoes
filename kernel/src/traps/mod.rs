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
    unsafe {
        idt.double_fault
            .set_handler_fn(exceptions::on_double_fault)
            .set_stack_index(DOUBLE_FAULT_STACK_IDX as u16)
    };

    idt[IrqNums::Com1 as u8].set_handler_fn(interrupts::on_com1_interrupt);

    idt
});

static GDT: spin::LazyLock<(GlobalDescriptorTable, [SegmentSelector; 3])> =
    spin::LazyLock::new(|| {
        let mut gdt = GlobalDescriptorTable::new();
        let code_selector = gdt.append(Descriptor::kernel_code_segment());
        let data_selector = gdt.append(Descriptor::kernel_data_segment());
        let tss_selector = gdt.append(Descriptor::tss_segment(&TSS));
        (gdt, [code_selector, data_selector, tss_selector])
    });

pub fn init() {
    GDT.0.load();
    unsafe {
        let [kcode_sel, kdata_sel, tss_sel] = GDT.1;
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
