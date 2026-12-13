/* Convert one packet from a command-line data pipeline to JSON. */
#include "telemetry_v1.h"
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc != 2) {
        fputs("usage: report L1:HEX...\n", stderr);
        return 2;
    }
    th_telemetry_v1_handle *packet = NULL;
    th_telemetry_v1_buffer report = {0};
    th_telemetry_v1_view input = {argv[1], strlen(argv[1])};
    int status = th_telemetry_v1_create(input, &packet);
    if (status == TH_TELEMETRY_V1_OK)
        status = th_telemetry_v1_call_report(packet, &report);
    th_telemetry_v1_destroy(&packet);
    FILE *stream = status == TH_TELEMETRY_V1_OK ? stdout : stderr;
    if (report.data) {
        fwrite(report.data, 1, report.len, stream);
        fputc('\n', stream);
    } else {
        fprintf(stream, "input error %d\n", status);
    }
    th_telemetry_v1_release(&report);
    return status;
}
