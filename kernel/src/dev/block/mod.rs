pub mod ramdisk;

pub trait BlockDevice {
    #[allow(dead_code)]
    fn block_size(&self) -> usize;
    #[allow(dead_code)]
    fn read_block(&self, buf: &mut [u8], start: usize, size: usize) -> Result<usize, ()>;
}
