#ifndef THORN_BRIDGE_V1
#define THORN_BRIDGE_V1
#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>
/* UTF-8. Read exactly len bytes, not strlen. Views are borrowed for the call.
   A returned buffer remains valid until release(data) after copying, or must
   have static/caller lifetime if release is NULL. This applies to errors too. */
typedef struct { const char *data; size_t len; } ThornView;
typedef struct {
    bool ok;
    const char *data;
    size_t len;
    void (*release)(const char *data);
} ThornResult;
/* Counts are in elements, not bytes. Input is borrowed for this call.
   Copy the selected output before releasing values.data once (even on
   error). Error text must have at least that lifetime. */
typedef struct { const float *data; size_t len; } ThornF32View;
typedef struct {
    bool ok;
    ThornF32View values;
    ThornView error;
    void (*release)(const float *data);
} ThornF32Result;
/* As above, but an arbitrary byte sequence, not UTF-8. */
typedef struct { const uint8_t *data; size_t len; } ThornU8View;
typedef struct {
    bool ok;
    ThornU8View values;
    ThornView error;
    void (*release)(const uint8_t *data);
} ThornU8Result;
#endif
