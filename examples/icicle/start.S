/* M-mode entry contract. Only the first U54 may touch RAM and UART.
   A distinct post-CSR label lets the single-hart instruction fixture
   supply U54 identity. The board model starts at _start instead. */
.section .text.entry,"ax"
.balign 4
.globl _start
_start:
    csrr a0, mhartid
.globl thorn22_hart_entry
thorn22_hart_entry:
    li t0, 1
    bne a0, t0, thorn22_halt
    csrw mie, zero
    csrci mstatus, 8
    la sp, __stack_top
    la t0, trap
    csrw mtvec, t0

    la t0, __bss_start
    la t1, __bss_end
1:  bgeu t0, t1, 2f
    sd zero, 0(t0)
    addi t0, t0, 8
    j 1b
2:  la t0, __stack_bottom
    li t1, 0x5a5a5a5a5a5a5a5a
3:  bgeu t0, sp, 4f
    sd t1, 0(t0)
    addi t0, t0, 8
    j 3b
4:  call board_main

.globl thorn22_halt
thorn22_halt:
    wfi
    j thorn22_halt

.balign 4
trap:
    la t0, proof_status
    li t1, 8
    sd t1, 0(t0)
    la t0, proof_detail
    csrr t1, mcause
    sd t1, 0(t0)
    j thorn22_halt
