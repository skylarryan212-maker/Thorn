/* Packet decoder, independent of Thorn. The wire format is ASCII "L1:"
 * followed by one or more big-endian 24-bit lap times in hexadecimal.
 * A successful call fills caller-owned samples and returns their count. */
#ifndef LAP_DECODE_H
#define LAP_DECODE_H
#include <stddef.h>
#include <stdint.h>

static size_t lap_decode(const char *data, size_t len, uint32_t *out, size_t capacity) {
    if (len < 9 || (len - 3) % 6 || (len - 3) / 6 > capacity ||
        data[0] != 'L' || data[1] != '1' || data[2] != ':') return 0;
    size_t count = (len - 3) / 6;
    for (size_t i = 0; i < count; ++i) {
        uint32_t value = 0;
        for (size_t j = 0; j < 6; ++j) {
            unsigned char c = (unsigned char)data[3 + 6 * i + j];
            unsigned digit;
            if (c >= '0' && c <= '9') digit = c - '0';
            else if (c >= 'a' && c <= 'f') digit = c - 'a' + 10;
            else if (c >= 'A' && c <= 'F') digit = c - 'A' + 10;
            else return 0;
            value = value * 16 + digit;
        }
        out[i] = value;
    }
    return count;
}
#endif
