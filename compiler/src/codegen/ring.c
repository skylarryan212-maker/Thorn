
$ENABLE
/* The proof bounds the coefficient norm. PMULDQ evaluates four signed
   i32 products in i64 lanes. Even rejected inputs have bounded low halves;
   never commit until all original samples have passed the width test. */
__attribute__((target("avx2"), noinline))
static bool $NAME(const int64_t *data, const int64_t *weights, int64_t *out) {
    typedef int V __attribute__((vector_size(32)));
    typedef long long W __attribute__((vector_size(32)));
    typedef unsigned long long U __attribute__((vector_size(32)));
    W partial = {0};
    U high = {0};
    int i = 0;
    #pragma GCC unroll 16
    for (; i <= $SIZE - 4; i += 4) {
        U samples;
        V terms;
        memcpy(&samples, data + i, sizeof samples);
        memcpy(&terms, weights + i, sizeof terms);
        partial += __builtin_ia32_pmuldq256((V)samples, terms);
        high |= samples + 2147483648ULL;
    }
    if ((high[0] | high[1] | high[2] | high[3]) >> 32) return false;
    int64_t sum = partial[0] + partial[1] + partial[2] + partial[3];
    for (; i < $SIZE; ++i) {
        if (((uint64_t)data[i] + 2147483648ULL) >> 32) return false;
        sum += data[i] * weights[i];
    }
    *out = sum;
    return true;
}
#endif
