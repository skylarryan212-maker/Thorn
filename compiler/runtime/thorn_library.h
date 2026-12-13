
/* No main, process hooks, argument handling or changes to host stream modes.
   The serialized handle lifetime scopes the otherwise immortal constants. */
struct $P_handle { Str value; };
static size_t library_handles;

static void library_init(void) {
$SET_FILES    for (int c = 0; c < 256; ++c) {
        char b = (char)c;
        rt_char_strs[c] = str_immortal(&b, 1);
        rt_char_strs[c]->ascii = c < 128;
    }
    init_lits();
}

int $P_create($P_view input, $P_handle **out) {
    if (!out || *out || (!input.data && input.len)) return $U_INVALID_ARGUMENT;
    if (input.len > $U_MAX_INPUT) return $U_TOO_LONG;
    if (!th_valid_utf8((const unsigned char *)input.data, input.len)) return $U_BAD_UTF8;
    $P_handle *h = malloc(sizeof *h);
    if (!h) return $U_NOMEM;
    if (!library_handles) library_init();
    h->value = str_new(input.data, (int64_t)input.len);
    ++library_handles;
    *out = h;
    return $U_OK;
}

void $P_destroy($P_handle **slot) {
    if (!slot || !*slot) return;
    $P_handle *h = *slot;
    *slot = NULL;
    release_str(h->value);
    free(h);
    if (--library_handles) return;
    for (int i = 0; i < 256; ++i) {
        rt_free(rt_char_strs[i]);
        rt_char_strs[i] = NULL;
    }
    for (size_t i = 0; i < sizeof lit / sizeof *lit; ++i) {
        rt_free(lit[i]);
        lit[i] = NULL;
    }
#ifdef THORN_DEBUG_ALLOC
    if (rt_live != 0) rt_debug_fail("library leaked live allocations");
    rt_forever = 0;
#endif
}

void $P_release($P_buffer *slot) {
    if (!slot) return;
    free((void *)slot->data);
    *slot = ($P_buffer){0};
}

/* A returned value is owned (+1) even when it aliases the input or a literal.
   Copy across the boundary before dropping it, including on the error path. */
static int library_copy(bool ok, Str text, $P_buffer *out) {
    size_t n = (size_t)str_bytes(text);
    char *copy = malloc(n ? n : 1);
    if (copy && n) memcpy(copy, str_ptr(text), n);
    release_str(text);
    if (!copy) return $U_NOMEM;
    *out = ($P_buffer){copy, n};
    return ok ? $U_OK : $U_ERROR;
}
