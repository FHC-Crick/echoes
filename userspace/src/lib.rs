#![no_std]

use core::arch::asm;

pub mod syscall;

/// Shared entry point for userspace programs.
///
/// The program binary must define `extern "C" fn user_main() -> !`.
/// Before calling it, this entry stub relocates the position-independent
/// image to wherever it was loaded and zeroes `.bss`.
#[macro_export]
macro_rules! entry {
    () => {
        core::arch::global_asm!(
            r#"
            .section .text.entry, "ax", @progbits
            .global _start
            .hidden _start
            .type _start, @function
_start:
            cld
            # Compute the runtime load address (link-time __image_start is 0).
            lea rbx, [rip + __image_start]

            # Apply every R_X86_64_RELATIVE in .rela.dyn (24 bytes: offset, info, addend).
            lea r12, [rip + __rela_start]
            lea r13, [rip + __rela_end]
1:
            cmp r12, r13
            jae 2f
            mov rax, [r12]
            mov rcx, [r12 + 16]
            add rax, rbx
            add rcx, rbx
            mov [rax], rcx
            add r12, 24
            jmp 1b
2:
            # Zero the BSS area.
            lea rdi, [rip + __bss_start]
            lea rcx, [rip + __bss_end]
            sub rcx, rdi
            xor eax, eax
            rep stosb

            # Align the stack for the SysV ABI before calling Rust code.
            and rsp, -16
            lea rax, [rip + user_main]
            call rax
            ud2
            .size _start, . - _start
            "#
        );
    };
}

pub struct Printer;

impl core::fmt::Write for Printer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let _ = syscall::write(1, bytes, bytes.len());
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        let _ = $crate::Printer.write_fmt(format_args!($($arg)*));
    }};
}

#[macro_export]
macro_rules! println {
    () => ($crate::print!("\r\n"));
    ($($arg:tt)*) => ($crate::print!("{}\r\n", format_args!($($arg)*)));
}

pub fn syscall(nr_syscall: usize, args: [usize; 6]) -> isize {
    let ret: isize;
    unsafe {
        asm!(
            "syscall",
            inlateout("rax") nr_syscall as isize => ret,
            in("rdi") args[0],
            in("rsi") args[1],
            in("rdx") args[2],
            in("r10") args[3],
            in("r8") args[4],
            in("r9") args[5],
            lateout("rcx") _,
            lateout("r11") _,
            options(nostack),
        );
    }
    ret
}
