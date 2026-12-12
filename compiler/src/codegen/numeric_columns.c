/* Numeric projections of one held whitespace split. No strings escape
   this cursor; ordinary conversion handles uncommon inputs and errors. */
typedef struct {
    int64_t next, pos;
} RtColumnCursor;
typedef struct {
    const char *p;
    int64_t n;
} RtColumnWord;

static inline RtColumnWord rt_column_seek(Str src, RtColumnCursor *c, int64_t target, int line) {
    const char *p = str_ptr(src);
    const int64_t n = str_bytes(src);
    int64_t i = c->pos;
    /* Generated targets cannot be negative and increase strictly, with
       checked arithmetic. Advance over exactly str_next_ws's delimiters.
       A failed lookup knows the full length and uses the same index error. */
    while (i < n) {
        while (i < n && rt_isspace((unsigned char)p[i])) i++;
        if (i == n) break;
        int64_t j = rt_ws_end(p, i + 1, n);
        if (c->next++ == target) {
            c->pos = j;
            return (RtColumnWord){p + i, j - i};
        }
        i = j;
    }
    (void)rt_index(target, c->next, line);
    return (RtColumnWord){p, 0};
}
static inline int64_t rt_column_int(Str src, RtColumnCursor *c, int64_t target, int at, int line) {
    RtColumnWord word = rt_column_seek(src, c, target, at);
    int64_t v;
    if (rt_parse_dec_mem(word.p, word.n, &v)) return v;
    return rt_parse_int_piece(src, word.p, word.n, line);
}
static inline double rt_column_float(Str src, RtColumnCursor *c, int64_t target, int at, int line) {
    RtColumnWord word = rt_column_seek(src, c, target, at);
    double v;
    if (word.n < 128 && rt_float_fast(word.p, word.n, &v)) return v;
    Str text = rt_piece(src, word.p, word.n);
    v = rt_parse_float(text, line);
    release_str(text);
    return v;
}
