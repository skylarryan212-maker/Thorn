/* Match the application's process peak RSS metric from the same OS. */
#include <stdint.h>
#if defined(_WIN32)
#include <windows.h>
#include <psapi.h>
int64_t batch_peak_kib(void) {
    typedef BOOL (WINAPI *PeakFn)(HANDLE, PPROCESS_MEMORY_COUNTERS, DWORD);
    HMODULE core = GetModuleHandleW(L"kernel32.dll");
    PeakFn peak = core ? (PeakFn)GetProcAddress(core, "K32GetProcessMemoryInfo") : NULL;
    PROCESS_MEMORY_COUNTERS counters = {0};
    counters.cb = sizeof counters;
    if (!peak || !peak(GetCurrentProcess(), &counters, sizeof counters)) return -1;
    return (int64_t)(counters.PeakWorkingSetSize / 1024);
}
#elif defined(__linux__)
#include <stdio.h>
int64_t batch_peak_kib(void) {
    long peak = -1;
    char line[128];
    FILE *status = fopen("/proc/self/status", "r");
    if (!status) return -1;
    while (fgets(line, sizeof line, status))
        if (sscanf(line, "VmHWM: %ld", &peak) == 1) break;
    fclose(status);
    return (int64_t)peak;
}
#elif defined(__APPLE__)
#include <sys/resource.h>
int64_t batch_peak_kib(void) {
    struct rusage r;
    if (getrusage(RUSAGE_SELF, &r)) return -1;
    return (int64_t)(r.ru_maxrss / 1024);
}
#else
int64_t batch_peak_kib(void) { return -1; }
#endif
