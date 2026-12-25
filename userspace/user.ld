OUTPUT_FORMAT(elf64-x86-64)
ENTRY(_start)

SECTIONS
{
    . = 0;
    __image_start = .;

    .text : {
        KEEP(*(.text.entry))
        *(.text .text.*)
    }

    .rodata : ALIGN(8) {
        *(.rodata .rodata.*)
    }

    .data.rel.ro : ALIGN(8) {
        *(.data.rel.ro .data.rel.ro.*)
    }

    .rela.dyn : ALIGN(8) {
        __rela_start = .;
        KEEP(*(.rela.dyn))
        __rela_end = .;
    }

    .got : ALIGN(8) {
        *(.got .got.*)
    }

    .data : ALIGN(8) {
        *(.data .data.*)
    }

    .dynamic : ALIGN(8) {
        *(.dynamic)
    }

    .bss : ALIGN(8) {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        __bss_end = .;
    }

    __image_end = .;

    /DISCARD/ : {
        *(.eh_frame .eh_frame_hdr)
        *(.comment)
        *(.note .note.*)
        *(.llvm_addrsig)
        *(.dynsym .dynstr .hash .gnu.hash)
        *(.interp)
    }
}
