/* Narrow trusted boundary: own one MMUART and read CLINT mtime. The scalar
   filter is generated from the existing Thorn source; no libc or heap. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#define UART_BASE UINT64_C(0x20100000) /* Icicle MMUART1 */
#define MTIME UINT64_C(0x0200bff8)
#define FRAME_TICKS UINT64_C(2000000)
#define SESSION_TICKS UINT64_C(30000000)
#define POLL_LIMIT UINT32_C(32000000)
#define STACK_MAGIC UINT64_C(0x5a5a5a5a5a5a5a5a)

enum { RBR_THR_DLL, IER_DLM, FCR, LCR, MCR, LSR };
enum { RX_READY = 1, RX_ERROR = 30, TX_READY = 32 };
enum { READY = 1, DONE, BAD_FRAME, TIMEOUT, UART_ERROR, TX_TIMEOUT, FILTER_ERROR };
enum { MAX_SAMPLES = 128, MIN_MS = 10000, MAX_MS = 14095, START_STATE = 2048 };
typedef struct { char bytes[64]; unsigned len; } Line;
extern char __stack_bottom[], __stack_top[];
extern int64_t thorn_step(int64_t sample, int64_t state);
extern _Noreturn void thorn22_halt(void);

/* Debugger-visible, zeroed by startup. Terminal state is written only
   after the last UART byte was accepted or the operation failed. */
volatile uint64_t proof_status;
volatile uint64_t proof_detail;

static uint8_t uart_read(unsigned index) {
    return *(volatile uint8_t *)(uintptr_t)(UART_BASE + 4u*index);
}
static void uart_write(unsigned index, uint8_t value) {
    *(volatile uint8_t *)(uintptr_t)(UART_BASE + 4u*index) = value;
}
static uint64_t now(void) {
    volatile const uint32_t *lo = (volatile const uint32_t *)(uintptr_t)MTIME;
    volatile const uint32_t *hi = (volatile const uint32_t *)(uintptr_t)(MTIME + 4u);
    uint32_t before, low, after;
    do {
        before = *hi;
        low = *lo;
        after = *hi;
    } while (before != after);
    return ((uint64_t)before << 32) | low;
}
static void uart_init(void) {
    uart_write(LCR, 3);
    uart_write(IER_DLM, 0);
    uart_write(LCR, 0x83);
    /* The emulator's MMUART clock is not a qualified physical baud rate. */
    uart_write(RBR_THR_DLL, 4);
    uart_write(IER_DLM, 0);
    uart_write(LCR, 3);
    uart_write(MCR, 0);
    uart_write(FCR, 7);
}

static unsigned tx(const char *data, unsigned len, bool guard_rx) {
    const uint64_t begin = now();
    for (unsigned i = 0; i < len; ++i) {
        for (uint32_t polls = 0;; ++polls) {
            if (polls >= POLL_LIMIT || now()-begin >= FRAME_TICKS) return TX_TIMEOUT;
            const uint8_t status = uart_read(LSR);
            if (guard_rx && (status & RX_ERROR)) return UART_ERROR;
            if (status & TX_READY) break;
        }
        uart_write(RBR_THR_DLL, (uint8_t)data[i]);
    }
    return 0;
}
static _Noreturn void fail(unsigned code, uint64_t detail) {
    proof_detail = detail;
    if (code == BAD_FRAME) (void)tx("ERR frame\n", 10, false);
    if (code == TIMEOUT) (void)tx("ERR timeout\n", 12, false);
    if (code == UART_ERROR) (void)tx("ERR uart\n", 9, false);
    if (code == FILTER_ERROR) (void)tx("ERR filter\n", 11, false);
    proof_status = code;
    thorn22_halt();
}
_Noreturn void thorn_fault(int line) { fail(FILTER_ERROR, (uint32_t)line); }

static void append(Line *line, char byte) {
    if (line->len >= sizeof line->bytes) fail(BAD_FRAME, 0);
    line->bytes[line->len++] = byte;
}
static void text(Line *line, const char *value) {
    while (*value) append(line, *value++);
}
static void number(Line *line, uint64_t value) {
    char reverse[20];
    unsigned n = 0;
    do {
        reverse[n++] = (char)('0' + value%10);
        value /= 10;
    } while (value);
    while (n) append(line, reverse[--n]);
}
static void hex(Line *line, uint32_t value) {
    static const char digits[] = "0123456789abcdef";
    for (unsigned digit = 8; digit; --digit)
        append(line, digits[(value >> (4u*(digit-1))) & 15u]);
}
static void emit(const Line *line) {
    unsigned status = tx(line->bytes, line->len, true);
    if (status) fail(status, 0);
}
static uint32_t crc_line(uint32_t crc, const Line *line) {
    for (unsigned i = 0; i < line->len; ++i) {
        crc ^= (uint8_t)line->bytes[i];
        for (unsigned bit = 0; bit < 8; ++bit)
            crc = (crc >> 1) ^ (UINT32_C(0xedb88320) & (0u-(crc & 1u)));
    }
    return crc;
}

/* One bounded frame, fixed storage. Waiting for the first byte before a
   session is intentional. Once started, limit both time and poll work. */
static void read_frame(Line *line, bool active, uint64_t session) {
    line->len = 0;
    bool started = active;
    uint64_t begin = now();
    uint32_t polls = 0;
    for (;;) {
        if (started) {
            const uint64_t clock = now();
            if (++polls >= POLL_LIMIT || clock-begin >= FRAME_TICKS ||
                (active && clock-session >= SESSION_TICKS)) fail(TIMEOUT, 0);
        }
        const uint8_t status = uart_read(LSR);
        if (status & RX_ERROR) fail(UART_ERROR, status & RX_ERROR);
        if (!(status & RX_READY)) continue;
        const uint8_t byte = uart_read(RBR_THR_DLL);
        if (byte == '\n') return;
        if (!started) {
            started = true;
            begin = now();
        }
        if (byte < 32 || byte > 126 || line->len == 24) fail(BAD_FRAME, line->len);
        append(line, (char)byte);
    }
}
static unsigned field(const Line *line, char prefix) {
    if (line->len < 3 || line->len > 7 ||
        line->bytes[0] != prefix || line->bytes[1] != ' ' ||
        (line->len > 3 && line->bytes[2] == '0')) fail(BAD_FRAME, 0);
    unsigned value = 0;
    for (unsigned i = 2; i < line->len; ++i) {
        const char c = line->bytes[i];
        if (c < '0' || c > '9') fail(BAD_FRAME, i);
        value = value*10u + (unsigned)(c-'0');
    }
    return value;
}
static uint64_t touched_stack(void) {
    const uintptr_t top = (uintptr_t)__stack_top;
    for (uintptr_t p = (uintptr_t)__stack_bottom; p < top; p += 8)
        if (*(volatile const uint64_t *)p != STACK_MAGIC) return top-p;
    return 0;
}

_Noreturn void board_main(void) {
    uart_init();
    proof_status = READY;
    unsigned written = tx("THORN22 1\n", 10, true);
    if (written) fail(written, 0);

    Line input, output;
    read_frame(&input, false, 0);
    const unsigned count = field(&input, 'B');
    if (!count || count > MAX_SAMPLES) fail(BAD_FRAME, count);
    const uint64_t start = now();
    output.len = 0;
    text(&output, "B ");
    number(&output, count);
    append(&output, '\n');
    emit(&output);
    uint32_t crc = UINT32_MAX;
    int64_t state = START_STATE;
    for (unsigned i = 1; i <= count; ++i) {
        read_frame(&input, true, start);
        const unsigned sample = field(&input, 'S');
        if (sample < MIN_MS || sample > MAX_MS) fail(BAD_FRAME, sample);
        state = thorn_step((int64_t)sample - MIN_MS, state);
        if (state < 0 || state > MAX_MS-MIN_MS) fail(FILTER_ERROR, 0);
        output.len = 0;
        text(&output, "D ");
        number(&output, i);
        append(&output, ' ');
        number(&output, sample);
        append(&output, ' ');
        number(&output, (uint64_t)state + MIN_MS);
        append(&output, '\n');
        crc = crc_line(crc, &output);
        emit(&output);
    }
    output.len = 0;
    text(&output, "E ");
    number(&output, count);
    append(&output, ' ');
    hex(&output, ~crc);
    append(&output, ' ');
    number(&output, touched_stack());
    append(&output, ' ');
    number(&output, now()-start);
    append(&output, '\n');
    emit(&output);
    proof_status = DONE;
    thorn22_halt();
}
