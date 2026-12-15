
/* Only for private string heaps. A list slot's reference is moved into
   the heap, back out on pop, or released at reset/scope exit. No slots
   outside [0, len) own anything. */
typedef struct { uint64_t prefix; Str value; } HpItem_$K;
typedef struct { int64_t len, cap; HpItem_$K *a; } Hp_$K;

static inline int64_t hp_len_$K(const Hp_$K *h) { return h->len; }
static void hp_free_$K(Hp_$K *h) {
    for (int64_t i = 0; i < h->len; ++i) release_str(h->a[i].value);
    if (h->a) rt_free(h->a);
    *h = (Hp_$K){0};
}

/* Zero padding cannot invert lexicographic byte order. Ties (including
   embedded zeros and shared prefixes) still use the full comparison. */
static inline uint64_t hp_prefix_$K(Str s) {
    int64_t n = str_bytes(s);
    const char *p = str_ptr(s);
    if (n >= 8) return __builtin_bswap64(rt_r8(p));
    char bytes[8] = {0};
    rt_copy(bytes, p, n);
    return __builtin_bswap64(rt_r8(bytes));
}
static inline bool hp_less_$K(HpItem_$K x, HpItem_$K y) {
    return x.prefix != y.prefix ? x.prefix < y.prefix : cmp_str(x.value, y.value) < 0;
}
static inline void hp_up_$K(HpItem_$K *a, int64_t i, HpItem_$K v) {
    while (i > 0) {
        int64_t p = (i - 1) / 4;
        if (!hp_less_$K(v, a[p])) break;
        a[i] = a[p];
        i = p;
    }
    a[i] = v;
}
static void hp_push_$K(Hp_$K *h, Str s) {
    if (h->len == h->cap) {
        h->cap = rt_grow(h->cap, rt_len_add(h->len, 1));
        h->a = (HpItem_$K *)rt_realloc(h->a, rt_array_bytes(0, h->cap, sizeof(*h->a)));
    }
    hp_up_$K(h->a, h->len++, (HpItem_$K){hp_prefix_$K(s), s});
}
static Str hp_pop_$K(Hp_$K *h, int line) {
    if (!h->len) rt_panic(line, "pop from an empty heap");
    HpItem_$K *a = h->a;
    Str top = a[0].value;
    int64_t n = --h->len, i = 0;
    if (!n) return top;
    HpItem_$K last = a[n];
    /* Move the least child into the hole, then bubble the last item up.
       First prove 4*i+1 < n; group four siblings in two pairs. */
    while (n >= 2 && i <= (n - 2) / 4) {
        int64_t c = 4 * i + 1;
        if (n - c >= 4) {
            int64_t left = c + hp_less_$K(a[c + 1], a[c]);
            int64_t right = c + 2 + hp_less_$K(a[c + 3], a[c + 2]);
            c = hp_less_$K(a[right], a[left]) ? right : left;
        } else {
            for (int64_t j = c + 1; j < n; ++j)
                if (hp_less_$K(a[j], a[c])) c = j;
        }
        a[i] = a[c];
        i = c;
    }
    hp_up_$K(a, i, last);
    return top;
}
