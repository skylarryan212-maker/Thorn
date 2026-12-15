/* checked carry prefix */
if (!$DEST && $END > 0 && (uint64_t)$CARRY <= 1) {
    const int64_t radix = $RADIX;
    if (radix >= 2 && radix <= INT64_MAX / 2 + 1) {
        int64_t n = len_$LK($LEFT);
        if (len_$RK($RIGHT) < n) n = len_$RK($RIGHT);
        if ($END < n) n = $END;
        int64_t good = 0;
        while (good < n && (uint64_t)$LEFT->data[good] < (uint64_t)radix
                        && (uint64_t)$RIGHT->data[good] < (uint64_t)radix) ++good;
        if (good) {
            /* Same capacity as good ordinary pushes. No speculation past
               the first non-digit, short input, or end of the range. */
            int64_t cap = 0;
            while (cap < good) cap = rt_grow(cap, cap + 1);
            $DEST = alloc_$K(cap);
            for (; $INDEX < good; ++$INDEX) {
                /* At most 2 * (radix - 1) + 1 <= INT64_MAX. Both inputs
                   stay immutable, the result is fresh, and carry stays 0/1. */
                $BINDER = $INDEX;
                $SUM = $LEFT->data[$INDEX] + $RIGHT->data[$INDEX] + $CARRY;
                $CARRY = $SUM >= radix;
                $DEST->data[$INDEX] = $SUM - $CARRY * radix;
            }
            $DEST->len = $INDEX;
        }
    }
}
