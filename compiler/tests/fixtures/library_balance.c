/* Optional GNU ld check of direct allocations from the linked test, decoder
 * and library. This is not a process-wide heap profiler. */
#include <stdio.h>
#include <stdlib.h>
void *__real_malloc(size_t);
void *__real_calloc(size_t, size_t);
void *__real_realloc(void *, size_t);
void __real_free(void *);
int run_cycles(void);
static size_t made, dropped;
void *__wrap_malloc(size_t n) {
    void *p = __real_malloc(n);
    if (p) ++made;
    return p;
}
void *__wrap_calloc(size_t n, size_t width) {
    void *p = __real_calloc(n, width);
    if (p) ++made;
    return p;
}
void *__wrap_realloc(void *ptr, size_t n) {
    if (!n) abort();
    int new_allocation = ptr == NULL;
    void *p = __real_realloc(ptr, n);
    if (new_allocation && p) ++made;
    return p;
}
void __wrap_free(void *p) {
    if (p) ++dropped;
    __real_free(p);
}
int main(void) {
    int rc = run_cycles();
    printf("allocations=%zu releases=%zu\n", made, dropped);
    if (!made || made != dropped) return 2;
    return rc;
}
