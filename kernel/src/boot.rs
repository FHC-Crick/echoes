use bootloader_api::BootInfo;

static BOOT_INFO: spin::Once<&'static BootInfo> = spin::Once::new();

pub fn init(bootinfo: &'static BootInfo) {
    BOOT_INFO.call_once(|| bootinfo);
}

#[allow(dead_code)]
pub fn boot_info() -> &'static BootInfo {
    BOOT_INFO.get().expect("boot info not initialized")
}
