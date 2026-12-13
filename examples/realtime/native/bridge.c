/* The host only supplies pacing and timing, never a hot-path operation. */
#include "thorn.h"
#ifdef _WIN32
#include <windows.h>
int64_t th_user_now(void) {
    LARGE_INTEGER freq, count;
    if (!QueryPerformanceFrequency(&freq) || !QueryPerformanceCounter(&count)
        || freq.QuadPart <= 0 || count.QuadPart < 0) return -1;
    double ns = (double)count.QuadPart / (double)freq.QuadPart * 1e9;
    return ns < 0x1p63 ? (int64_t)ns : -1;
}
#else
#include <time.h>
#include <errno.h>
int64_t th_user_now(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC, &t) || t.tv_sec < 0
        || t.tv_sec > (INT64_MAX-999999999)/1000000000) return -1;
    return (int64_t)t.tv_sec * 1000000000 + t.tv_nsec;
}
#endif

bool th_user_wait_until(int64_t due) {
    for (;;) {
        int64_t now = th_user_now();
        if (now < 0) return false;
        if (now >= due) return true;
        int64_t ns = due - now;
        if (ns > 1000000000) return false;
#ifdef _WIN32
        Sleep((DWORD)((ns + 999999) / 1000000));
#else
        struct timespec delay = {ns / 1000000000, ns % 1000000000};
        if (nanosleep(&delay, NULL) && errno != EINTR) return false;
#endif
    }
}
