    .section .text.start, "ax"
    .globl _start, halt
_start:
    la sp, _stack_top
    call process
halt:
    j halt
