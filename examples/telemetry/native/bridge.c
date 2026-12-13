/* The library owns this adapter. Neither host has to know the decoder ABI. */
#include "thorn.h"
#include "lapdecode.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void dispose(const char *data) { free((void *)data); }
static ThornResult failure(const char *s) {
    return (ThornResult){false, s, strlen(s), NULL};
}

ThornResult th_user_decode(ThornView input) {
    uint32_t samples[256];
    size_t n = lap_decode(input.data, input.len, samples, 256);
    if (!n) return failure("invalid L1 packet");
    /* At most eight digits per sample plus separator and final NUL. */
    size_t capacity = 9 * n + 1;
    char *data = malloc(capacity);
    if (!data) return failure("decoder out of memory");
    size_t used = 0;
    for (size_t i = 0; i < n; ++i) {
        int written = snprintf(data + used, capacity - used, "%s%u",
                               i ? "," : "", (unsigned)samples[i]);
        if (written < 0 || (size_t)written >= capacity - used) {
            free(data);
            return failure("decoder formatting failed");
        }
        used += (size_t)written;
    }
    return (ThornResult){true, data, used, dispose};
}
