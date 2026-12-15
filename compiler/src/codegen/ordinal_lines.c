
/* An immutable input backs each borrowed span. Remember the exact next
   line and byte across adjacent positive windows, including early exits. */
typedef struct { int64_t row, byte; } RtLineHint;
static inline void rt_ordinal_window(Str s, bool has_lo, int64_t lo, bool has_hi, int64_t hi,
                                     int64_t *pos, int64_t *left, RtLineHint *hint) {
    if (lo >= 0 && hi >= 0 && hint->row == lo) {
        *pos = hint->byte;
        *left = !has_hi ? INT64_MAX - lo : (hi > lo ? hi - lo : 0);
    } else {
        rt_line_window(s, has_lo, lo, has_hi, hi, pos, left);
    }
    /* rt_line_window need not seek when the window is empty. Negative
       bounds use the ordinary row count and must not seed the hint. */
    hint->row = lo >= 0 && hi >= 0 && *left > 0 ? lo + *left : -1;
}

static inline int64_t rt_ordinal_end(Str s, int64_t i, int64_t n) {
#if defined(__SSE2__) && (defined(__GNUC__) || defined(__clang__))
    /* Most short lines fit in one bounded read; never load past EOF. */
    if (n - i >= 16) {
        typedef char Block __attribute__((vector_size(16)));
        Block x;
        memcpy(&x, s->data + i, 16);
        unsigned mask = (unsigned)__builtin_ia32_pmovmskb128((Block)(x == 10));
        if (mask) return i + __builtin_ctz(mask);
        i += 16;
    }
#endif
    return rt_line_end(s, i, n);
}

static inline int64_t rt_ordinal_span(Str s, int64_t start, int64_t *pos) {
    int64_t n = str_bytes(s), end = rt_ordinal_end(s, start, n);
    *pos = end < n ? end + 1 : n;
    return end > start && s->data[end - 1] == '\r' ? end - 1 : end;
}
