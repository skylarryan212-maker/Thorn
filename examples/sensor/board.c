/* RV64IM lab board: single core, little-endian mailbox, no OS or heap.
   The host owns inputs before entry and may inspect outputs only at halt.
   Numeric fields are aligned 64-bit words. */
#include <stdint.h>
enum { CAP = 128, COMPLETE = 1, TOO_MANY = 2, CHECKED_FAULT = 3 };
typedef struct {
    uint64_t count, status, completed, fault_line;
    int64_t initial;
    int64_t samples[CAP], result[CAP];
} Mailbox;
_Static_assert(sizeof(Mailbox) == (5 + 2 * CAP) * 8, "unexpected mailbox layout");
#define IO ((volatile Mailbox *)(uintptr_t)0x20000000)
extern int64_t thorn_step(int64_t sample, int64_t state);
extern _Noreturn void halt(void);

_Noreturn void thorn_fault(int line) {
    IO->fault_line = (uint64_t)line;
    IO->status = CHECKED_FAULT;
    halt();
}

_Noreturn void process(void) {
    IO->completed = IO->fault_line = 0;
    const uint64_t n = IO->count;
    if (n > CAP) {
        IO->status = TOO_MANY;
        halt();
    }
    int64_t state = IO->initial;
    for (uint64_t i = 0; i < n; ++i) {
        state = thorn_step(IO->samples[i], state);
        IO->result[i] = state;
        IO->completed = i + 1;
    }
    IO->status = COMPLETE;
    halt();
}
