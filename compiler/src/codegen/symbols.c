
/* Closed, insertion-only string -> int index. Only existing keys escape
   through the original first-seen operations, never a pointer to a slot.
   Unoccupied cells use a null Str. The empty key has its own slot. */
typedef struct { Str key; int64_t value; } RtSymbol;
typedef struct {
    RtSymbol *a, blank;
    uint64_t mask;
    int64_t count;
    bool has_blank;
    int64_t *ids, used, cap;
} RtSymbols;

static void rt_symbols_clear(RtSymbols *m) {
    if (m->a) {
        for (uint64_t i = 0; i <= m->mask; ++i) release_str(m->a[i].key);
        rt_free(m->a);
    }
    if (m->ids) rt_free(m->ids);
    *m = (RtSymbols){0};
}

/* hash_str sets bit zero. Drop it before masking. At least one empty
   slot always remains. Hash equality alone is never a match. */
static inline RtSymbol *rt_symbols_pos(RtSymbols *m, const char *p, int64_t n, uint64_t h) {
    if (!m->a) return NULL;
    for (uint64_t i = (h >> 1) & m->mask;; i = (i + 1) & m->mask) {
        RtSymbol *r = &m->a[i];
        Str key = r->key;
        if (!key || (key->hash == h && key->len == n && rt_bytes_eq(key->data, p, n))) return r;
    }
}

static void rt_symbols_grow(RtSymbols *m) {
    int64_t old = m->a ? (int64_t)(m->mask + 1) : 0;
    int64_t size = old ? rt_len_add(old, old) : 8;
    RtSymbol *prior = m->a;
    m->a = (RtSymbol *)rt_calloc(1, rt_array_bytes(0, size, sizeof(RtSymbol)));
    m->mask = (uint64_t)size - 1;
    for (int64_t i = 0; i < old; ++i) {
        if (!prior[i].key) continue;
        uint64_t j = (prior[i].key->hash >> 1) & m->mask;
        while (m->a[j].key) j = (j + 1) & m->mask;
        m->a[j] = prior[i];
    }
    if (prior) rt_free(prior);
}

static inline int64_t rt_symbols_get(RtSymbols *m, Str k, int line) {
    if (!str_bytes(k)) {
        if (m->has_blank) return m->blank.value;
    } else {
        RtSymbol *r = rt_symbols_pos(m, k->data, k->len, hash_str(k));
        if (r && r->key) return r->value;
    }
    Str shown = NULL;
    repr_str(&shown, k);
    rt_panic(line, "key not found: %.*s", (int)str_bytes(shown), str_ptr(shown));
}

/* Negative cursor means emit one leading string before the split. Keep
   only the split IDs for the second pass, including every duplicate.
   No pointer to a borrowed span or a hash slot survives the iteration. */
static inline RtSymbol *rt_symbols_next(RtSymbols *m, int64_t *cursor, Str head, Str source, int64_t value, bool *fresh) {
    bool first = *cursor < 0;
    int64_t lo = 0, n;
    const char *p;
    uint64_t h;
    if (first) {
        *cursor = 0;
        n = str_bytes(head);
        if (!n) {
            *fresh = !m->has_blank;
            if (*fresh) { m->has_blank = true; m->blank.value = value; }
            return &m->blank;
        }
        p = head->data;
        h = hash_str(head);
    } else {
        p = str_ptr(source);
        int64_t end = str_bytes(source);
        lo = *cursor;
        while (lo < end && rt_isspace((unsigned char)p[lo])) ++lo;
        if (lo == end) return NULL;
        *cursor = rt_ws_end(p, lo + 1, end);
        p += lo;
        n = *cursor - lo;
        h = rt_hash_bytes(p, n) | UINT64_C(1);
    }
    RtSymbol *r = rt_symbols_pos(m, p, n, h);
    *fresh = !r || !r->key;
    if (*fresh) {
        /* Keep the load at or below 5/8. A successful allocation
           bounds the capacity by SIZE_MAX / sizeof(RtSymbol). */
        if (!m->a || (uint64_t)m->count >= (m->mask + 1) * 5 / 8) {
            rt_symbols_grow(m);
            r = rt_symbols_pos(m, p, n, h);
        }
        if (first) {
            r->key = retain_str(head);
        } else {
            r->key = rt_piece(source, p, n);
            r->key->hash = h;
        }
        r->value = value;
        ++m->count;
    }
    if (!first) {
        if (m->used == m->cap) {
            m->cap = rt_grow(m->cap, rt_len_add(m->used, 1));
            m->ids = (int64_t *)rt_realloc(m->ids, rt_array_bytes(0, m->cap, sizeof(int64_t)));
        }
        m->ids[m->used++] = r->value;
    }
    return r;
}
