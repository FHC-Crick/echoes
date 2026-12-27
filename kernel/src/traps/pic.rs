use pic8259::ChainedPics;

pub const PIC1_OFFSET: u8 = 32;
pub const PIC2_OFFSET: u8 = PIC1_OFFSET + 8;

pub static PICS: spin::Mutex<ChainedPics> =
    spin::Mutex::new(unsafe { ChainedPics::new(PIC1_OFFSET, PIC2_OFFSET) });

pub fn init() {
    let mut pics = PICS.lock();
    unsafe {
        pics.initialize();

        // 0xef = mask IRQ0–3,5–7; leave IRQ4 (COM1) unmasked. Slave fully masked.
        pics.write_masks(0xef, 0xff);
    }
}
