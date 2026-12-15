/* Private point-only signed-integer map. Zero is a real user key,
   stored in a separate slot so empty cells need no tag array. */
typedef struct { int64_t key, value; } RtIntCell;
typedef struct {
    RtIntCell *a;
    uint64_t mask;
    int64_t len, zero;
    bool has_zero, removed;
    unsigned shift; /* 64 - log2(capacity) while allocated */
} RtIntIndex;

static inline void rt_index_clear(RtIntIndex *m) {
    if (m->a) rt_free(m->a);
    *m = (RtIntIndex){0};
}

/* Use the high bits of a wrapped unsigned product. Fold the high word
   first so widely spaced keys also vary the low bits before multiplying.
   Used on allocated tables only: capacity starts at 8 and doubles. */
static inline uint64_t rt_index_home(const RtIntIndex *m, int64_t key) {
    uint64_t u = (uint64_t)key;
    u ^= u >> 32;
    return (u * UINT64_C(0x9e3779b97f4a7c15)) >> m->shift;
}

/* Called only for a nonzero key; at least one empty cell is guaranteed. */
static inline uint64_t rt_index_pos(const RtIntIndex *m, int64_t key) {
    uint64_t i = rt_index_home(m, key);
    while (m->a[i].key != 0 && m->a[i].key != key) i = (i + 1) & m->mask;
    return i;
}

static inline const int64_t *rt_index_value(const RtIntIndex *m, int64_t key) {
    if (key == 0) return m->has_zero ? &m->zero : NULL;
    if (!m->a) return NULL;
    uint64_t i = rt_index_pos(m, key);
    return m->a[i].key ? &m->a[i].value : NULL;
}

static inline int64_t rt_index_get(const RtIntIndex *m, int64_t key, int line) {
    const int64_t *p = rt_index_value(m, key);
    if (!p) rt_panic(line, "key not found: %lld", (long long)key);
    return *p;
}

static inline int64_t rt_index_default(const RtIntIndex *m, int64_t key) {
    const int64_t *p = rt_index_value(m, key);
    return p ? *p : 0;
}

static void rt_index_grow(RtIntIndex *m) {
    int64_t old = m->a ? (int64_t)(m->mask + 1) : 0;
    int64_t cap = old ? rt_len_add(old, old) : 8;
    size_t bytes = rt_array_bytes(0, cap, sizeof(RtIntCell));
    /* Large tables: one expanded array plus a placement bitmap.
       A settled cell is never moved again. An unsettled occupant is a
       pending entry: place the carried pair and continue with that occupant
       until an empty cell terminates the chain. Every occupied cell in
       the old prefix is encountered by the scan or carried by a chain. */
    if (old >= 16384) {
        m->a = (RtIntCell *)rt_realloc(m->a, bytes);
        memset(m->a + old, 0, bytes / 2);
        m->mask = (uint64_t)cap - 1;
        m->shift--;
        uint64_t *placed = (uint64_t *)rt_calloc((size_t)cap / 64, sizeof(uint64_t));
        for (uint64_t i = (uint64_t)old; i-- > 0;) {
            if (!m->a[i].key || (placed[i >> 6] & (UINT64_C(1) << (i & 63)))) continue;
            RtIntCell entry = m->a[i];
            m->a[i].key = 0;
            do {
                uint64_t j = rt_index_home(m, entry.key);
                while (placed[j >> 6] & (UINT64_C(1) << (j & 63))) j = (j + 1) & m->mask;
                RtIntCell next = m->a[j];
                m->a[j] = entry;
                placed[j >> 6] |= UINT64_C(1) << (j & 63);
                entry = next;
            } while (entry.key);
        }
        rt_free(placed);
        return;
    }
    RtIntCell *prior = m->a;
    m->a = (RtIntCell *)rt_calloc(bytes, 1);
    m->mask = (uint64_t)cap - 1;
    m->shift = old ? m->shift - 1 : 61;
    for (int64_t i = 0; i < old; i++) {
        if (prior[i].key != 0) m->a[rt_index_pos(m, prior[i].key)] = prior[i];
    }
    if (prior) rt_free(prior);
}

static inline int64_t *rt_index_slot(RtIntIndex *m, int64_t key) {
    if (key == 0) {
        if (!m->has_zero) { m->has_zero = true; m->zero = 0; m->len++; }
        return &m->zero;
    }
    if (!m->a) rt_index_grow(m);
    uint64_t i = rt_index_pos(m, key);
    if (m->a[i].key != 0) return &m->a[i].value;
    uint64_t cap = m->mask + 1;
    /* Leave slack for moving clusters after a deletion. Grow only on
       insertion, not on erase or replacement. Accumulators keep 13/16. */
    uint64_t occupied = (uint64_t)(m->len - m->has_zero);
    uint64_t limit = m->removed ? cap / 2 : cap / 2 + cap / 4 + cap / 16;
    if (occupied >= limit) {
        rt_index_grow(m);
        i = rt_index_pos(m, key);
    }
    m->a[i] = (RtIntCell){key, 0};
    m->len++;
    return &m->a[i].value;
}

/* Statement-only pop: no retained value or slot pointer. Shift a cell
   into the hole iff its linear probe passed that hole. Unsigned masked
   distances include wraparound; an empty cell always ends the cluster. */
static inline void rt_index_erase(RtIntIndex *m, int64_t key, int line) {
    if (key == 0) {
        if (!m->has_zero) rt_panic(line, "key not found: 0");
        m->has_zero = false;
    } else {
        uint64_t hole = m->a ? rt_index_pos(m, key) : 0;
        if (!m->a || !m->a[hole].key)
            rt_panic(line, "key not found: %lld", (long long)key);
        for (uint64_t i = (hole + 1) & m->mask; m->a[i].key; i = (i + 1) & m->mask) {
            uint64_t home = rt_index_home(m, m->a[i].key);
            if (((hole - home) & m->mask) < ((i - home) & m->mask)) {
                m->a[hole] = m->a[i];
                hole = i;
            }
        }
        m->a[hole].key = 0;
    }
    m->removed = true;
    m->len--;
}
