/* A private min-heap of integer pairs can switch to buckets when many
   live entries share both components' high bits. This is the packed
   heap's unsigned order: keep the high bits once, use two levels of
   64-bit masks to find the minimum first component (12 bits), then
   order its ties by the complete remaining 16 bits. No priorities or
   duplicates are discarded. Only the current minimum needs tie masks. */
typedef struct { uint16_t *values; uint32_t len, cap; } HpBucket_$K;
typedef struct HpBins_$K {
    uint64_t prefix, top, rows[64];
    HpBucket_$K buckets[4096];
    uint32_t active;
    uint64_t ties, groups[16], bits[1024];
    uint32_t copies[65536];
} HpBins_$K;

static inline uint64_t hp_prefix_$K(uint64_t key) {
    return key & UINT64_C(0xfffff000ffff0000);
}

static void hp_bins_free_$K(HpBins_$K *b) {
    for (int i = 0; i < 4096; ++i)
        if (b->buckets[i].values) rt_free(b->buckets[i].values);
    rt_free(b);
}

static inline void hp_tie_$K(HpBins_$K *b, uint32_t y) {
    ++b->copies[y];
    b->bits[y >> 6] |= UINT64_C(1) << (y & 63);
    b->groups[y >> 12] |= UINT64_C(1) << ((y >> 6) & 63);
    b->ties |= UINT64_C(1) << (y >> 12);
}

/* All bin lengths and multiplicities are bounded by the total, which
   cannot exceed INT32_MAX. A doubled power-of-two capacity therefore
   fits uint32_t; the allocator also checks the byte count. */
static inline void hp_bin_push_$K(HpBins_$K *b, uint64_t key) {
    uint32_t x = (key >> 32) & 4095, y = key & 65535;
    if (b->ties && x == b->active) {
        hp_tie_$K(b, y);
        return;
    }
    HpBucket_$K *s = &b->buckets[x];
    if (!s->len) {
        b->rows[x >> 6] |= UINT64_C(1) << (x & 63);
        b->top |= UINT64_C(1) << (x >> 6);
    }
    if (s->len == s->cap) {
        s->cap = s->cap ? 2 * s->cap : 8;
        size_t bytes = rt_array_bytes(0, s->cap, sizeof(*s->values));
        s->values = (uint16_t *)rt_realloc(s->values, bytes);
    }
    s->values[s->len++] = (uint16_t)y;
}

/* Called with a positive total length. Each summary bit means precisely
   that its child mask is nonempty. If there are no active ties, top
   must be nonzero. A push ahead of active restores the binary heap.
   With no active ties, even the old active key goes to the buckets so
   it cannot jump ahead of a newly inserted smaller one. */
static inline uint64_t hp_bin_pop_$K(HpBins_$K *b) {
    if (!b->ties) {
        uint32_t row = __builtin_ctzll(b->top);
        uint32_t x = (row << 6) + __builtin_ctzll(b->rows[row]);
        b->rows[row] &= b->rows[row] - 1;
        if (!b->rows[row]) b->top &= b->top - 1;
        b->active = x;
        HpBucket_$K *s = &b->buckets[x];
        for (uint32_t i = 0; i < s->len; ++i) hp_tie_$K(b, s->values[i]);
        rt_free(s->values);
        *s = (HpBucket_$K){0};
    }
    uint32_t r = __builtin_ctzll(b->ties);
    uint32_t g = (r << 6) + __builtin_ctzll(b->groups[r]);
    uint32_t y = (g << 6) + __builtin_ctzll(b->bits[g]);
    if (!--b->copies[y]) {
        b->bits[g] &= b->bits[g] - 1;
        if (!b->bits[g]) {
            b->groups[r] &= b->groups[r] - 1;
            if (!b->groups[r]) b->ties &= b->ties - 1;
        }
    }
    return b->prefix | ((uint64_t)b->active << 32) | y;
}

/* Wait for 512 pops with at least 16K entries each. The counter then
   saturates: no retry after a failed preflight or restoration. This
   avoids migration for large heaps inspected just a handful of times. */
static void hp_try_bins_$K(Hp_$K *h) {
    if (h->len > INT32_MAX) return;
    uint64_t prefix = hp_prefix_$K(h->a[0]);
    for (int64_t i = 1; i < h->len; ++i)
        if (hp_prefix_$K(h->a[i]) != prefix) return;
    HpBins_$K *b = (HpBins_$K *)rt_calloc(1, sizeof(*b));
    b->prefix = prefix;
    for (int64_t i = 0; i < h->len; ++i) hp_bin_push_$K(b, h->a[i]);
    h->bins = b;
    rt_free(h->a);
    h->a = NULL;
    h->cap = 0;
}

/* Sorted output is already a binary min-heap. Restore just once, in
   linear time, before the ordinary push (including wide fallback).
   Also restore on a push below 128 live entries: for sparse reuse
   after draining, ordinary pushes avoid per-bucket allocations. */
static RT_COLD void hp_restore_$K(Hp_$K *h) {
    h->cap = rt_grow(h->len, rt_len_add(h->len, 1));
    h->a = (uint64_t *)rt_alloc(rt_array_bytes(0, h->cap, sizeof(*h->a)));
    for (int64_t i = 0; i < h->len; ++i) h->a[i] = hp_bin_pop_$K(h->bins);
    hp_bins_free_$K(h->bins);
    h->bins = NULL;
}
