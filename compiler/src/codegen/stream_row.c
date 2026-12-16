
/* A try-read, not a different grammar. Each column needs at most nine
   available bytes (optional minus, up to seven digits and its delimiter).
   Short tails, partial blocks, long numbers, other separators and invalid
   records stay with the normal line reader, arity check and conversions. */
static inline bool rt_decimal_row(int64_t *values, int count) {
    if (rt_in.hi - rt_in.lo < 9 * count) return false;
    const char *start = rt_in.buf + rt_in.lo;
    const char *p = start;
    #pragma GCC unroll 4
    for (int i = 0; i < count; i++) {
        bool neg = *p == '-';
        p += neg;
        /* As in rt_fill_ws_ints: no carry or borrow before the first
           non-digit. Only the first set high bit is significant. */
        uint64_t w = rt_r8(p);
        uint64_t stop = ((w + UINT64_C(0x4646464646464646)) |
                         (w - UINT64_C(0x3030303030303030))) & UINT64_C(0x8080808080808080);
        if (!stop || (stop & 128)) return false;
        unsigned bits = (unsigned)__builtin_ctzll(stop) - 7; /* 8..56 */
        if (p[bits / 8] != (i + 1 == count ? '\n' : ' ')) return false;
        uint64_t x = (w & UINT64_C(0x0f0f0f0f0f0f0f0f)) << (64 - bits);
        x = (x * 10 + (x >> 8)) & UINT64_C(0x00ff00ff00ff00ff);
        x = (x * 100 + (x >> 16)) & UINT64_C(0x0000ffff0000ffff);
        int64_t v = (uint32_t)(x * 10000 + (x >> 32));
        values[i] = neg ? -v : v;
        p += bits / 8 + 1;
    }
    rt_in.lo += p - start;
    return true;
}
