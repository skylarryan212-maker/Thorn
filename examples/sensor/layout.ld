ENTRY(_start)
MEMORY {
  FLASH (rx) : ORIGIN = 0x10000, LENGTH = 8K
  MAILBOX (rw) : ORIGIN = 0x20000000, LENGTH = 4K
  STACK (rw) : ORIGIN = 0x20002000, LENGTH = 4K
}
SECTIONS {
  .text : { KEEP(*(.text.start)) *(.text*) *(.rodata*) *(.srodata*) } > FLASH
  .data : { *(.sdata*) *(.data*) *(.bss*) *(.sbss*) *(COMMON) } > MAILBOX
  ASSERT(halt == ORIGIN(FLASH) + 16, "halt must follow the reset instructions")
  ASSERT(SIZEOF(.data) == 0, "no writable globals allowed")
  _stack_top = ORIGIN(STACK) + LENGTH(STACK);
}
