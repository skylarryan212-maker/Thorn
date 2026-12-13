/* No allocator, C library, OS, or unwinding. The board supplies a non-returning
   checked fault handler. step has no calls, loops or managed values. */
#include <stdbool.h>
#include <stdint.h>
/* Compiler temporaries have scalar size and need no host memset. */
#define memset __builtin_memset
#if !defined(__riscv) || __riscv_xlen != 64 || !defined(__riscv_mul) || !defined(__riscv_div)
#error "compile this translation unit for RV64IM"
#endif
extern _Noreturn void thorn_fault(int line);
/* There is no allocator entry point to guard. The checker rejects
   any call or non-scalar value before emitting this translation unit. */
#define CHECKED(name, builtin) \
    static inline int64_t name(int64_t a, int64_t b, int line) { \
        int64_t result; \
        if (builtin(a, b, &result)) thorn_fault(line); \
        return result; \
    }
CHECKED(rt_add, __builtin_add_overflow)
CHECKED(rt_sub, __builtin_sub_overflow)
CHECKED(rt_mul, __builtin_mul_overflow)
#undef CHECKED
static inline int64_t rt_neg(int64_t a, int line) {
    return rt_sub(0, a, line);
}
static inline int64_t rt_floordiv(int64_t a, int64_t b, int line) {
    if (!b || (a == INT64_MIN && b == -1)) thorn_fault(line);
    int64_t q = a / b, r = a % b;
    return q - (r && ((r < 0) != (b < 0)));
}
static inline int64_t rt_mod(int64_t a, int64_t b, int line) {
    if (!b) thorn_fault(line);
    if (b == -1) return 0;
    int64_t r = a % b;
    return r && ((r < 0) != (b < 0)) ? r + b : r;
}
