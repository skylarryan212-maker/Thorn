// Model a timing display: keep a running best across packets from stdin.
// The C++ class owns its C resources. No C++ data crosses the ABI.
#include "telemetry_v1.h"
#include <stdio.h>
#include <string.h>

class Packet {
    th_telemetry_v1_handle *handle = nullptr;
    th_telemetry_v1_buffer message{};
public:
    Packet() = default;
    Packet(const Packet &) = delete;
    Packet &operator=(const Packet &) = delete;
    ~Packet() {
        th_telemetry_v1_release(&message);
        th_telemetry_v1_destroy(&handle);
    }
    int best(const char *data, size_t len, int64_t &value) {
        int rc = th_telemetry_v1_create({data, len}, &handle);
        if (rc == TH_TELEMETRY_V1_OK)
            rc = th_telemetry_v1_call_fastest(handle, &value, &message);
        if (rc != TH_TELEMETRY_V1_OK) {
            if (message.data) {
                fwrite(message.data, 1, message.len, stderr);
                fputc('\n', stderr);
            } else fprintf(stderr, "input error %d\n", rc);
        }
        return rc;
    }
};

int main() {
    char line[1540]; // L1: plus 256 samples and an optional CR before LF.
    int64_t record = 0;
    int errors = 0;
    for (;;) {
        size_t len = 0;
        int c;
        bool too_long = false;
        while ((c = getchar()) != EOF && c != '\n') {
            if (len == sizeof line) too_long = true;
            else line[len++] = static_cast<char>(c);
        }
        if (c == EOF && !len) break;
        if (len && line[len - 1] == '\r') --len;
        Packet packet;
        int64_t best = 0;
        if (too_long || len > 1539) {
            fputs("packet too long\n", stderr);
            errors = 1;
        } else if (packet.best(line, len, best)) {
            errors = 1;
        } else if (!record || best < record) {
            record = best;
            printf("%lld:%02lld.%03lld\n", (long long)(record / 60000),
                   (long long)(record / 1000 % 60), (long long)(record % 1000));
        }
    }
    return errors || ferror(stdin);
}
