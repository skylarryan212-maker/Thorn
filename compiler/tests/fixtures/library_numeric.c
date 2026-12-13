/* Numeric conversion has to behave like the Thorn CLI even when its host
 * uses a different decimal separator. No particular locale pack is required. */
#include "echo_v1.h"
#include <locale.h>
#include <stdio.h>
#include <string.h>

#define CHECK(exp) do { if (!(exp)) { \
    fprintf(stderr, "failed line %d: %s\n", __LINE__, #exp); return 1; } } while (0)

static int decimal(const char *s, int status, const char *expected) {
    th_echo_v1_handle *h = NULL;
    th_echo_v1_buffer b = {0};
    CHECK(!th_echo_v1_create((th_echo_v1_view){s, strlen(s)}, &h));
    CHECK(th_echo_v1_call_decimal(h, &b) == status);
    th_echo_v1_destroy(&h);
    CHECK(b.len == strlen(expected) && !memcmp(b.data, expected, b.len));
    th_echo_v1_release(&b);
    return 0;
}

static int check_locale(void) {
    char before[32], after[32];
    CHECK(snprintf(before, sizeof before, "%.1f", 1.5) > 0);
    CHECK(!decimal("1.5", TH_ECHO_V1_OK, "1.5|1.50"));
    /* This many digits exercises the libc fallback parser. */
    CHECK(!decimal("1.50000000000000000000", TH_ECHO_V1_OK, "1.5|1.50"));
    CHECK(!decimal("1,5", TH_ECHO_V1_ERROR, "invalid number for float(): '1,5'"));
    CHECK(snprintf(after, sizeof after, "%.1f", 1.5) > 0 && !strcmp(before, after));
    return 0;
}

int main(void) {
    CHECK(!check_locale());
    const char *names[] = {"fr_FR.UTF-8", "de_DE.UTF-8", "French_France.1252", "fr-FR"};
    int tested = 0;
    for (size_t i = 0; i < sizeof names / sizeof *names; ++i) {
        if (!setlocale(LC_NUMERIC, names[i]) || strcmp(localeconv()->decimal_point, ",")) continue;
        fprintf(stderr, "testing comma decimal: %s\n", names[i]);
        CHECK(!check_locale());
        tested = 1;
        break;
    }
    if (!tested) fprintf(stderr, "no comma-decimal locale installed; C locale only\n");
    CHECK(setlocale(LC_NUMERIC, "C"));
    /* The CLI parser currently clips its diagnostic preview at 60 bytes.
       A three-byte code point straddling that cut must not escape malformed. */
    char input[62];
    memset(input, 'x', 59);
    memcpy(input + 59, "\xe2\x82\xac", 3);
    th_echo_v1_handle *h = NULL, *valid = NULL;
    th_echo_v1_buffer b = {0};
    int64_t value = 100;
    CHECK(!th_echo_v1_create((th_echo_v1_view){input, sizeof input}, &h));
    CHECK(th_echo_v1_call_number(h, &value, &b) == TH_ECHO_V1_ERROR);
    CHECK(value == 100 && b.len);
    CHECK(!th_echo_v1_create((th_echo_v1_view){b.data, b.len}, &valid));
    th_echo_v1_release(&b);
    th_echo_v1_destroy(&valid);
    th_echo_v1_destroy(&h);
    return 0;
}
