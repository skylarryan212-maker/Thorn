
/* A nonescaping flat integer table grown only by appending zero rows.
   The logical length never changes representation. Store a dense prefix of
   columns per row, with the remaining columns implicitly zero until written. */
typedef struct { int64_t len, pitch, rows; RtNarrow cells; } RtRows;

static inline void rt_rows_init(RtRows *a, int64_t stride) {
    rt_narrow_free(&a->cells);
    *a = (RtRows){.len = stride, .rows = 1};
}

static inline void rt_rows_append(RtRows *a, int64_t stride) {
    a->len = rt_len_add(a->len, stride);
    ++a->rows; /* rows <= checked logical length */
    if (a->pitch) rt_narrow_extend_zero(&a->cells, a->pitch);
}

/* Adding columns cannot make the physical count exceed the checked
   logical length. Move from the back, including after a 64-bit widening. */
static RT_COLD void rt_rows_grow(RtRows *a, int64_t stride, int64_t col) {
    int64_t old = a->pitch, pitch = old ? old : 1;
    while (pitch <= col) pitch *= 2;
    if (pitch > stride) pitch = stride;
    int64_t rows = a->rows;
    rt_narrow_extend_zero(&a->cells, rows * (pitch - old));
    if (old) {
        size_t size = a->cells.wide ? sizeof(int64_t) : sizeof(int32_t);
        char *d = a->cells.data;
        for (int64_t r = rows - 1; r >= 0; --r) {
            memmove(d + r * pitch * size, d + r * old * size, old * size);
            memset(d + (r * pitch + old) * size, 0, (pitch - old) * size);
        }
    }
    a->pitch = pitch;
}

static inline void rt_rows_set(RtRows *a, int64_t i, int64_t val, int line, int64_t stride) {
    uint64_t u = rt_index(i, a->len, line);
    int64_t row = u / stride, col = u % stride;
    if (RT_UNLIKELY(col >= a->pitch)) rt_rows_grow(a, stride, col);
    rt_narrow_set(&a->cells, row * a->pitch + col, val, line);
}

/* row < rows and col < stride. A physical index is below rows * pitch,
   which cannot exceed the checked logical length rows * stride. */
static inline int64_t rt_rows_read(const RtRows *a, uint64_t row, uint64_t col) {
    if (RT_UNLIKELY(col >= (uint64_t)a->pitch)) return 0;
    uint64_t j = row * a->pitch + col;
    return a->cells.wide ? ((const int64_t *)a->cells.data)[j] : ((const int32_t *)a->cells.data)[j];
}

static RT_COLD int64_t rt_rows_flat(const RtRows *a, int64_t i, int line, uint64_t stride) {
    uint64_t u = rt_index(i, a->len, line);
    return rt_rows_read(a, u / stride, u % stride);
}

static inline int64_t rt_rows_get(const RtRows *a, int64_t i, int line, uint64_t stride, int64_t hint) {
    /* The flat subscript has already evaluated with all arithmetic checks.
       Even a stale hint is safe. For row < rows, the interval
       [row * stride, (row + 1) * stride) lies wholly in [0, len), so
       unsigned subtraction accepts only a nonnegative index in this row.
       Missing hints, negative indices and row crossings use rt_index. */
    uint64_t row = (uint64_t)hint, col = (uint64_t)i - row * stride;
    if (RT_UNLIKELY(row >= (uint64_t)a->rows || col >= stride))
        return rt_rows_flat(a, i, line, stride);
    return rt_rows_read(a, row, col);
}
