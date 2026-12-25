use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let linker_script = manifest_dir.join("user.ld");

    // Build position-independent executables using our own linker script.
    // The raw binary extracted from the ELF is self-relocating at startup.
    println!("cargo:rustc-link-arg-bins=-pie");
    println!(
        "cargo:rustc-link-arg-bins=-T{}",
        linker_script.display()
    );
    println!("cargo:rustc-link-arg-bins=-Bsymbolic");
    println!("cargo:rerun-if-changed=user.ld");
}
