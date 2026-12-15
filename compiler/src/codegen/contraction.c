
$ENABLE
/* Both factors fit signed i32, and the separate i64 proof covers every
   product and prefix sum. Each low 32-bit lane is the whole signed factor
   on little-endian x86. PMULDQ multiplies those lanes to four i64 results.
   Keep the row in i64, including the partial sums and the scalar tail. */
__attribute__((target("avx2"), noinline))
static void rt_contraction_i32(int64_t *restrict dst, const int64_t *src,
                               int64_t x, int64_t cols) {
    typedef int V __attribute__((vector_size(32)));
    typedef long long W __attribute__((vector_size(32)));
    const V factors = (V)(W){x,x,x,x};
    int64_t j = 0;
    #pragma GCC unroll 4
    for (; j <= cols - 4; j += 4) {
        V values;
        W sum;
        memcpy(&values, src + j, sizeof values);
        memcpy(&sum, dst + j, sizeof sum);
        sum += __builtin_ia32_pmuldq256(factors, values);
        memcpy(dst + j, &sum, sizeof sum);
    }
    for (; j < cols; ++j) dst[j] += x * src[j];
}
#endif
