use std::path::PathBuf;

fn main() {
    // set by cargo, build scripts should use this directory for output files
    let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    // set by cargo's artifact dependency feature, see
    // https://doc.rust-lang.org/nightly/cargo/reference/unstable.html#artifact-dependencies
    let kernel = PathBuf::from(std::env::var_os("CARGO_BIN_FILE_KERNEL_kernel").unwrap());

    let manifest_dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let initrd = manifest_dir.join("target").join("initrd.img");
    println!("cargo:rerun-if-changed={}", initrd.display());

    let mut uefi = bootloader::UefiBoot::new(&kernel);
    let mut bios = bootloader::BiosBoot::new(&kernel);
    if initrd.is_file() {
        uefi.set_ramdisk(&initrd);
        bios.set_ramdisk(&initrd);
    } else {
        println!(
            "cargo:warning={} not found; build it with `make userspace`",
            initrd.display()
        );
    }

    // create an UEFI disk image (optional)
    let uefi_path = out_dir.join("uefi.img");
    uefi.create_disk_image(&uefi_path).unwrap();

    // create a BIOS disk image
    let bios_path = out_dir.join("bios.img");
    bios.create_disk_image(&bios_path).unwrap();

    // pass the disk image paths as env variables to the
    println!("cargo:rustc-env=UEFI_PATH={}", uefi_path.display());
    println!("cargo:rustc-env=BIOS_PATH={}", bios_path.display());
}
