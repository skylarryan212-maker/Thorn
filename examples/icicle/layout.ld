/* Fixed candidate L2-LIM windows, not an eNVM/bootloader image. */
OUTPUT_ARCH(riscv)
ENTRY(_start)
MEMORY {
    IMAGE (rx) : ORIGIN = 0x08000000, LENGTH = 16K
    STATE (rw) : ORIGIN = 0x08004000, LENGTH = 4K
    STACK (rw) : ORIGIN = 0x08006000, LENGTH = 4K
}
PHDRS {
    image PT_LOAD FLAGS(5);
    state PT_LOAD FLAGS(6);
}
SECTIONS {
    .text : {
        KEEP(*(.text.entry))
        *(.text .text.*)
        *(.rodata .rodata.* .srodata .srodata.*)
    } > IMAGE :image
    .data : { *(.data .data.* .sdata .sdata.*) } > STATE :state
    .bss (NOLOAD) : {
        . = ALIGN(8);
        __bss_start = .;
        *(.sbss .sbss.* .bss .bss.* COMMON)
        . = ALIGN(8);
        __bss_end = .;
    } > STATE :state
    .stack (NOLOAD) : {
        __stack_bottom = .;
        . += LENGTH(STACK);
        __stack_top = .;
    } > STACK :NONE
    /DISCARD/ : { *(.comment .eh_frame .eh_frame.*) }
}
ASSERT(_start == ORIGIN(IMAGE), "firmware entry moved")
ASSERT(SIZEOF(.data) == 0, "initialised writable state is unsupported")
ASSERT(SIZEOF(.text) <= LENGTH(IMAGE), "image exceeds budget")
ASSERT(__bss_end <= ORIGIN(STATE) + LENGTH(STATE), "static RAM exceeds budget")
ASSERT((__stack_top % 16) == 0, "stack must be 16-byte aligned")
