/* Fast, bounded JSON array projection. No element objects or strings.
   Lone zero, signs, leading zeroes, decimal points and exponents are
   not positive integer tokens. Only JSON's four spaces are skipped. */
static $R $NAME(Str raw, int64_t low, int64_t high, int64_t limit, int64_t upper) {
    int64_t a, b;
    slice_bounds(rt_str_len(raw), true, low, true, high, &a, &b);
    a = str_offset(raw, a);
    b = str_offset(raw, b);
    const unsigned char *s = (const unsigned char *)str_ptr(raw) + a;
    size_t bytes = (size_t)(b - a);
    const unsigned char *end = s + bytes;
    $L out = NULL;
    int64_t n = 0, cap = 0;
    if (limit < 0 || upper < 1 || upper > INT32_MAX) goto bad;
    while (s < end && (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n')) ++s;
    if (s == end || *s++ != '[') goto bad;
    while (s < end && (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n')) ++s;
    if (s < end && *s == ']') goto close;
    /* Two bytes per item is a conservative upper bound with the brackets.
       Never allocate more than either the byte-derived or caller limit. */
    cap = (int64_t)(bytes / 2);
    if (cap > limit) cap = limit;
    for (;;) {
        if (s == end || *s < '1' || *s > '9' || n == cap) goto bad;
        uint64_t value;
        /* Four ASCII digits at once. All lanes require high nibble 3,
           and adding 6 must leave every high nibble unchanged.
           The lane test does not depend on host byte order. */
        uint32_t four = 0;
        if (end - s >= 4) memcpy(&four, s, sizeof four);
        const uint32_t mask = UINT32_C(0xf0f0f0f0), digit = UINT32_C(0x30303030);
        if ((four & mask) == digit && ((four + UINT32_C(0x06060606)) & mask) == digit) {
            value = (uint64_t)(1000 * (s[0] - '0') + 100 * (s[1] - '0') + 10 * (s[2] - '0') + (s[3] - '0'));
            s += 4;
        } else {
            value = *s++ - '0';
        }
        while (s < end && (unsigned)(*s - '0') <= 9) {
            /* At most 2^31-1 before the multiply, so uint64_t cannot wrap. */
            if (value > (uint64_t)upper) goto bad;
            value = 10 * value + (*s++ - '0');
        }
        if (value > (uint64_t)upper) goto bad;
        if (!out) out = alloc_$K(cap);
        out->data[n++] = (int32_t)value;
        while (s < end && (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n')) ++s;
        if (s == end) break;
        if (*s == ']') goto close;
        if (*s++ != ',') break;
        while (s < end && (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n')) ++s;
    }
    goto bad;
close:
    ++s;
    while (s < end && (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n')) ++s;
    if (s != end) goto bad;
    if (out) out->len = n;
    return ($R){.ok = true, .u.v = out};
bad:
    release_$K(out);
    const char *why = "expected a bounded JSON array of positive i32 integers";
    return ($R){.u.e = str_new(why, (int64_t)strlen(why))};
}
