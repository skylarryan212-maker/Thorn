/* Exercise only the artifact installed in the host's include/library directory.
 * A view is borrowed, a handle or output has exactly one owner. */
#include "telemetry_v1.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(expr) do { if (!(expr)) { \
    fprintf(stderr, "failed line %d: %s\n", __LINE__, #expr); \
    return 1; } } while (0)
#define VIEW(text) ((th_telemetry_v1_view){text, sizeof(text) - 1})
#define TEXT(buf, text) ((buf).len == sizeof(text) - 1 && \
    (buf).data && !memcmp((buf).data, text, (buf).len))

int main(void) {
    th_telemetry_v1_handle *a = NULL, *b = NULL;
    th_telemetry_v1_buffer out = {0};
    int64_t value = -1;
    th_telemetry_v1_destroy(NULL);
    th_telemetry_v1_release(NULL);
    CHECK(th_telemetry_v1_create(VIEW(""), NULL) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
    CHECK(th_telemetry_v1_create((th_telemetry_v1_view){NULL, 1}, &a) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
    const char *over_limit = calloc(TH_TELEMETRY_V1_MAX_INPUT + 1, 1);
    CHECK(over_limit != NULL);
    CHECK(th_telemetry_v1_create((th_telemetry_v1_view){over_limit, TH_TELEMETRY_V1_MAX_INPUT + 1}, &a) == TH_TELEMETRY_V1_TOO_LONG);
    free((void *)over_limit);
    CHECK(th_telemetry_v1_create(VIEW("\xc3"), &a) == TH_TELEMETRY_V1_BAD_UTF8);
    CHECK(th_telemetry_v1_create(VIEW("\xe2\x28\xa1"), &a) == TH_TELEMETRY_V1_BAD_UTF8);
    CHECK(!a);
    CHECK(th_telemetry_v1_call_fastest(a, &value, &out) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
    CHECK(th_telemetry_v1_create((th_telemetry_v1_view){0}, &a) == TH_TELEMETRY_V1_OK);
    CHECK(th_telemetry_v1_call_fastest(a, &value, &out) == TH_TELEMETRY_V1_ERROR);
    CHECK(TEXT(out, "invalid L1 packet") && value == -1);
    th_telemetry_v1_release(&out);
    th_telemetry_v1_destroy(&a);
    for (int i = 0; i < 512; ++i) {
        char packet[] = "L1:011701011CC3011170";
        CHECK(th_telemetry_v1_create(VIEW(packet), &a) == TH_TELEMETRY_V1_OK);
        memset(packet, 0, sizeof packet);
        CHECK(th_telemetry_v1_create(VIEW("L1:000001"), &a) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
        CHECK(th_telemetry_v1_create(VIEW("L1:000001"), &b) == TH_TELEMETRY_V1_OK);
        CHECK(th_telemetry_v1_call_fastest(a, NULL, &out) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
        CHECK(th_telemetry_v1_call_report(a, NULL) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
        CHECK(th_telemetry_v1_call_fastest(a, &value, &out) == TH_TELEMETRY_V1_OK);
        CHECK(value == 70000 && !out.data && !out.len);
        CHECK(th_telemetry_v1_call_fastest(b, &value, &out) == TH_TELEMETRY_V1_ERROR);
        CHECK(value == 70000 && TEXT(out, "lap outside 10000..1200000 ms"));
        CHECK(th_telemetry_v1_call_report(a, &out) == TH_TELEMETRY_V1_INVALID_ARGUMENT);
        CHECK(TEXT(out, "lap outside 10000..1200000 ms"));
        th_telemetry_v1_release(&out);
        CHECK(th_telemetry_v1_call_report(a, &out) == TH_TELEMETRY_V1_OK);
        th_telemetry_v1_destroy(&a);
        th_telemetry_v1_destroy(&a);
        th_telemetry_v1_destroy(&b);
        CHECK(!a && !b && TEXT(out, "{\"laps\":3,\"best_ms\":70000,\"mean_ms\":71441}"));
        th_telemetry_v1_release(&out);
        th_telemetry_v1_release(&out);
        CHECK(!out.data && !out.len);
    }
    return 0;
}
