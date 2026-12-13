/* One single-threaded session per CLI process. No shared Thorn heap
   crosses the boundary; both transfers are blocking for host memory. */
#include "thorn.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "opencl.h"

static const char *source =
    "#pragma OPENCL FP_CONTRACT OFF\n"
    "__kernel void heat(__global const float *src, __global float *dst, uint side) {\n"
    "    uint i = get_global_id(0);\n"
    "    uint x = i % side;\n"
    "    if (x == 0 || x == side - 1 || i < side || i >= side * (side-1)) {\n"
    "        dst[i] = src[i];\n"
    "    } else {\n"
    "        float across = src[i-1] + src[i+1];\n"
    "        float down = src[i-side] + src[i+side];\n"
    "        dst[i] = src[i]*0.5f + (across+down)*0.125f;\n"
    "    }\n"
    "}\n";

static Module module;
static Context context;
static Queue queue;
static Program program;
static Kernel kernel;
static char message[640];
static int64_t payload;
int64_t th_user_device_bytes(void) { return payload; }

bool th_user_close(void) {
    bool ok = true;
    if (kernel && ReleaseKernel(kernel)) ok = false;
    if (program && ReleaseProgram(program)) ok = false;
    if (queue && ReleaseCommandQueue(queue)) ok = false;
    if (context && ReleaseContext(context)) ok = false;
    if (module) unload(module);
    kernel = NULL;
    program = NULL;
    queue = NULL;
    context = NULL;
    module = NULL;
    return ok;
}

static ThornResult unavailable(const char *what, Status code) {
    th_user_close();
    snprintf(message, sizeof message, "%s (%d)", what, (int)code);
    return (ThornResult){false, message, strlen(message), NULL};
}

ThornResult th_user_open(void) {
    th_user_close();
    if (getenv("THORN_NO_GPU")) return unavailable("GPU disabled", 0);
    module = load();
    if (!module || !bind_opencl(module)) return unavailable("no OpenCL runtime", 0);
    Platform platforms[16];
    UInt count = 0;
    Status err = GetPlatformIDs(16, platforms, &count);
    if (err) return unavailable("cannot enumerate OpenCL platforms", err);
    Platform platform = NULL;
    Device device = NULL;
    for (UInt i = 0; i < count && i < 16; ++i) {
        Device candidate;
        if (!GetDeviceIDs(platforms[i], GPU_ONLY, 1, &candidate, NULL)) {
            platform = platforms[i];
            device = candidate;
            break;
        }
    }
    if (!device) return unavailable("no OpenCL GPU", 0);
    UInt little = 0;
    const UInt one = 1;
    if (GetDeviceInfo(device, DEVICE_ENDIAN_LITTLE, sizeof little, &little, NULL)
        || !little || *(const unsigned char *)&one != 1)
        return unavailable("requires little-endian device and host", 0);
    char name[256] = {0}, driver[256] = {0};
    if (GetDeviceInfo(device, DEVICE_NAME, sizeof name-1, name, NULL)
        || GetDeviceInfo(device, DRIVER_VERSION, sizeof driver-1, driver, NULL))
        return unavailable("cannot identify OpenCL GPU", 0);
    /* An implementation-defined default may refer to another vendor. */
    const intptr_t properties[] = {CONTEXT_PLATFORM, (intptr_t)platform, 0};
    context = CreateContext(properties, 1, &device, NULL, NULL, &err);
    if (err || !context) return unavailable("cannot create GPU context", err);
    queue = CreateCommandQueue(context, device, 0, &err);
    if (err || !queue) return unavailable("cannot create GPU queue", err);
    program = CreateProgramWithSource(context, 1, &source, NULL, &err);
    if (err || !program) return unavailable("cannot create GPU program", err);
    err = BuildProgram(program, 1, &device, "-cl-std=CL1.2", NULL, NULL);
    if (err) return unavailable("cannot build OpenCL 1.2 kernel", err);
    kernel = CreateKernel(program, "heat", &err);
    if (err || !kernel) return unavailable("cannot create GPU kernel", err);
    snprintf(message, sizeof message, "OpenCL %s driver %s", name, driver);
    return (ThornResult){true, message, strlen(message), NULL};
}

static void release_output(const float *p) { free((void *)p); }

static ThornF32Result failed(const char *what, Status error) {
    snprintf(message, sizeof message, "%s (%d)", what, (int)error);
    return (ThornF32Result){false, {NULL, 0}, {message, strlen(message)}, NULL};
}

ThornF32Result th_user_dispatch(ThornF32View in, int64_t width, int64_t steps) {
    payload = 0;
    if (!kernel) return failed("no active GPU session", 0);
    if (width < 3 || width > 2048 || steps < 1 || steps > 256 ||
        !in.data || in.len != (size_t)(width * width))
        return failed("bad dispatch shape", 0);
    const UInt side = (UInt)width;
    const size_t bytes = in.len * sizeof(float);
    Status err;
    Buffer src = NULL, dst = NULL;
    float *out = malloc(bytes);
    if (!out) return failed("cannot allocate readback", 0);
    const char *where = "GPU buffer allocation";
    src = CreateBuffer(context, READ_WRITE, bytes, NULL, &err);
    if (err || !src) goto done;
    dst = CreateBuffer(context, READ_WRITE, bytes, NULL, &err);
    if (err || !dst) goto done;
    where = "GPU buffer size query";
    size_t a, b;
    if ((err = GetMemObjectInfo(src, MEM_SIZE, sizeof a, &a, NULL))) goto done;
    if ((err = GetMemObjectInfo(dst, MEM_SIZE, sizeof b, &b, NULL))) goto done;
    if (a != bytes || b != bytes) goto done;
    payload = (int64_t)(a + b);
    where = "GPU upload";
    err = EnqueueWriteBuffer(queue, src, BLOCKING, 0, bytes, in.data, 0, NULL, NULL);
    if (err) goto done;
    where = "GPU kernel arguments";
    err = SetKernelArg(kernel, 2, sizeof side, &side);
    if (err) goto done;
    for (int64_t i = 0; i < steps; ++i) {
        where = "GPU kernel arguments";
        if ((err = SetKernelArg(kernel, 0, sizeof src, &src))) goto done;
        if ((err = SetKernelArg(kernel, 1, sizeof dst, &dst))) goto done;
        where = "GPU dispatch";
        err = EnqueueNDRangeKernel(queue, kernel, 1, NULL, &in.len, NULL, 0, NULL, NULL);
        if (err) goto done;
        Buffer prev = src;
        src = dst;
        dst = prev;
    }
    where = "GPU download";
    err = EnqueueReadBuffer(queue, src, BLOCKING, 0, bytes, out, 0, NULL, NULL);
    if (!err) where = NULL;
done:
    if (where) Finish(queue);
    /* Try both releases and preserve the first failure. Never publish a
       successful dispatch when the driver reported failed cleanup. */
    Buffer owned[] = {src, dst};
    for (size_t i = 0; i < 2; ++i) {
        if (!owned[i]) continue;
        Status cleanup = ReleaseMemObject(owned[i]);
        if (cleanup && !where) {
            where = "GPU buffer release";
            err = cleanup;
        }
    }
    if (where) {
        free(out);
        return failed(where, err);
    }
    return (ThornF32Result){true, {out, in.len}, {NULL, 0}, release_output};
}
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

/* Sample after the run, never within a timed dispatch. */
#ifdef _WIN32
#include <psapi.h>
int64_t th_user_host_peak_kib(void) {
    typedef BOOL (WINAPI *PeakFn)(HANDLE, PPROCESS_MEMORY_COUNTERS, DWORD);
    HMODULE core = GetModuleHandleW(L"kernel32.dll");
    PeakFn peak = core ? (PeakFn)GetProcAddress(core, "K32GetProcessMemoryInfo") : NULL;
    PROCESS_MEMORY_COUNTERS counters = {0};
    counters.cb = sizeof counters;
    if (!peak || !peak(GetCurrentProcess(), &counters, sizeof counters)) return -1;
    return (int64_t)(counters.PeakWorkingSetSize / 1024);
}
#elif defined(__linux__)
int64_t th_user_host_peak_kib(void) {
    long peak = -1;
    char line[128];
    FILE *status = fopen("/proc/self/status", "r");
    if (!status) return -1;
    while (fgets(line, sizeof line, status)) {
        if (sscanf(line, "VmHWM: %ld", &peak) == 1) break;
    }
    fclose(status);
    return (int64_t)peak;
}
#elif defined(__APPLE__)
#include <sys/resource.h>
int64_t th_user_host_peak_kib(void) {
    struct rusage r;
    if (getrusage(RUSAGE_SELF, &r)) return -1;
    return (int64_t)(r.ru_maxrss / 1024);
}
#else
int64_t th_user_host_peak_kib(void) { return -1; }
#endif
