
/* The source is a retained snapshot of the sequence, never a borrowed
   pointer into the buffer being appended to. Visit the delimiter or last
   character normally, including an incomplete final UTF-8 sequence. */
static inline int64_t rt_append_run(Str src, int64_t pos, Str *out, int64_t *chars,
                                    unsigned char a, unsigned char b) {
    const unsigned char *p = (const unsigned char *)src->data;
    const int64_t n = src->len;
    int64_t i = pos, count = 0;
    /* No checked +1 of a prefix can overflow. Otherwise keep each
       individual append and checked increment, including the error line. */
    if (chars && *chars > INT64_MAX - (n - pos)) return pos;
#if defined(__SSE2__) && (defined(__GNUC__) || defined(__clang__))
    /* Each byte before the first high bit or delimiter is one complete
       character. Start scalar decoding at the high bit, never past it. */
    while (n - i > 16) {
        typedef char Bytes __attribute__((vector_size(16)));
        Bytes x;
        memcpy(&x, p + i, sizeof x);
        unsigned mask = (unsigned)__builtin_ia32_pmovmskb128(x | (x == (char)a) | (x == (char)b));
        if (mask) {
            int prefix = __builtin_ctz(mask);
            i += prefix;
            count += prefix;
            if (p[i] < 128) goto append;
            break;
        }
        i += 16;
        count += 16;
    }
#endif
    while (p[i] != a && p[i] != b) {
        int64_t width = utf8_bounded_width(p[i], n - i);
        if (width == n - i) break;
        i += width;
        ++count;
    }
#if defined(__SSE2__) && (defined(__GNUC__) || defined(__clang__))
append:
#endif
    if (i != pos) {
        int64_t bytes = i - pos;
        str_reserve(out, bytes);
        Str d = *out;
        rt_copy(d->data + d->len, src->data + pos, bytes);
        d->len += bytes;
        d->data[d->len] = 0;
        d->hash = 0;
        d->ascii = -1;
        if (chars) *chars += count;
    }
    return i;
}
