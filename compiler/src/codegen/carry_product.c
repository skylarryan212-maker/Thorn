/* checked product prefix */
if ($LIST && $LIST->rc == 1 && $END > 0 && $END <= len_$K($LIST)) {
    const int64_t radix = $RADIX;
    const int64_t factor = $FACTOR;
    int64_t bound;
    if (radix >= 2 && factor > 0 && factor <= radix
            && (uint64_t)$CARRY < (uint64_t)factor
            && !__builtin_mul_overflow(radix, factor, &bound)) {
        for (; $INDEX < $END; ++$INDEX) {
            const int64_t digit = $LIST->data[$INDEX];
            if (RT_UNLIKELY((uint64_t)digit >= (uint64_t)radix)) break;
            /* digit * factor + carry < radix * factor. Divide the product
               independently of the incoming carry, then correct by 0 or 1:
               low <= radix + factor - 2 < radix * factor, low < 2*radix.
               Thus the outgoing carry is the exact quotient, still < factor. */
            const int64_t product = digit * factor;
            const int64_t high = (uint64_t)product / (uint64_t)radix;
            const int64_t low = product - high * radix + $CARRY;
            $BINDER = $INDEX;
            $SUM = product + $CARRY;
            $LIST->data[$INDEX] = low - (low >= radix) * radix;
            $CARRY = high + (low >= radix);
        }
    }
}
