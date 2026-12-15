
$ENABLE
__attribute__((target("avx2"), noinline))
static int64_t $NAME(int64_t *dst, const int64_t *src, int64_t hi$PARAMS) {
    typedef int32_t V __attribute__((vector_size(32)));
    typedef int64_t W __attribute__((vector_size(64)));
    typedef signed char B __attribute__((vector_size(8)));
    if (((uint64_t)src[0] | (uint64_t)dst[0]) >> 30) return 0;
    V past = (V){0} + (int32_t)src[0];
    V left = (V){0} + (int32_t)dst[0];
    V ramp = (V){1,2,3,4,5,6,7,8} * $STEP;
    int64_t j = 0;
    for (; j <= hi-8; j += 8) {
        W wide;
        memcpy(&wide, src+j+1, sizeof wide);
        uint64_t mask = 0;
        for (int k=0; k<8; ++k) mask |= (uint64_t)wide[k];
        if (mask >> 30) break;
        /* Each source is in [0,2^30). Each weight is in [0,65535].
           Each output is capped by a source plus one weight, so even
           a further step or an eight-step ramp fits signed 32 bits. */
        V x = __builtin_convertvector(wide, V);
        V prev = __builtin_shufflevector(past,x,7,8,9,10,11,12,13,14);
        past = x;
        $LOAD
        V a = x + $ABOVE, b = prev + cost;
        /* Subtract the ramp to turn min(previous + step, bound)
           into a plain inclusive prefix min, then restore it. */
#define THORN_SCAN_MIN(a,b) ((((a)<(b)) & (a)) | (((a)>=(b)) & (b)))
        V v = THORN_SCAN_MIN(a,b) - ramp;
        V s = __builtin_shufflevector(v,v,0,0,1,2,3,4,5,6);
        v = THORN_SCAN_MIN(v,s);
        s = __builtin_shufflevector(v,v,0,0,0,1,2,3,4,5);
        v = THORN_SCAN_MIN(v,s);
        s = __builtin_shufflevector(v,v,0,0,0,0,0,1,2,3);
        v = THORN_SCAN_MIN(v,s);
        v = THORN_SCAN_MIN(v,left) + ramp;
#undef THORN_SCAN_MIN
        left = __builtin_shufflevector(v,v,7,7,7,7,7,7,7,7);
        W result = __builtin_convertvector(v,W);
        memcpy(dst+j+1, &result, sizeof result);
    }
    /* The original checked loop takes the first unproved block and tail. */
    return j;
}
#endif
