
$ENABLE
__attribute__((target("avx2"), noinline))
static void $NAME(int64_t count$PARAMS, int64_t *index, double *score, double *last) {
    typedef double V __attribute__((vector_size(32)));
    typedef int64_t I __attribute__((vector_size(32)));
$LOAD
    V best[2], final[2];
    I winner[2] = {0};
    int64_t j = 0;
    #pragma GCC unroll 2
    for (int b=0; b<2; ++b) best[b] = $COST;
    for (j=1; j<count; ++j) {
        #pragma GCC unroll 2
        for (int b=0; b<2; ++b) {
            V q = $COST;
            final[b] = q;
            /* Strict, ordered compare. Bit selection preserves the earlier
               value even for ties, signed zeros and unordered comparisons. */
            I take = (I)(q < best[b]);
            winner[b] = (take & (I){j,j,j,j}) | (~take & winner[b]);
            best[b] = (V)((take & (I)q) | (~take & (I)best[b]));
        }
    }
    memcpy(index, winner, sizeof winner);
    memcpy(score, best, sizeof best);
    memcpy(last, final, sizeof final);
}
#endif
