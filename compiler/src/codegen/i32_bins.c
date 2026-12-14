/* Closed-range validation and a dense count. Each bin fits a signed i32
   because there cannot be more increments than source elements. */
static $R $NAME($L values, int64_t first, int64_t width) {
    int64_t len = len_$K(values);
    $L bins = NULL;
    if (len > INT32_MAX || first < INT32_MIN || first > INT32_MAX ||
        width < 0 || width > 1048576) goto bad;
    if (!width && !len) return ($R){.ok = true};
    if (!width) goto bad;
    bins = alloc_$K(width);
    memset(bins->data, 0, (size_t)width * sizeof bins->data[0]);
    for (int64_t i = 0; i < len; ++i) {
        int64_t index = (int64_t)values->data[i] - first;
        if ((uint64_t)index >= (uint64_t)width) goto bad;
        ++bins->data[index];
    }
    bins->len = width;
    return ($R){.ok = true, .u.v = bins};
bad:
    release_$K(bins);
    const char *why = "integer is outside the bounded i32 histogram";
    return ($R){.u.e = str_new(why, (int64_t)strlen(why))};
}
