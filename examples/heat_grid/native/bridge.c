/* One single-threaded session per CLI process. No shared Thorn heap
   crosses the boundary; both transfers are blocking for host memory. */
#include "thorn.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
/* The standalone compiler provides ABI types rather than app prototypes. */
int64_t th_user_now(void);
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

/* Same step as heat(), but each independent tray has its own fixed edges.
   Only this audited kernel is selectable by the reusable batch interface. */
static const char *tray_source =
    "#pragma OPENCL FP_CONTRACT OFF\n"
    "__kernel void trays(__global const float *src, __global float *dst, uint side) {\n"
    "    uint x = get_global_id(0), y = get_global_id(1), tray = get_global_id(2);\n"
    "    uint i = (tray*side+y)*side+x;\n"
    "    if (x == 0 || x == side - 1 || y == 0 || y == side - 1) {\n"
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
static bool cleanup_failed;
int64_t th_user_device_bytes(void) { return payload; }

enum Phase { UNRESERVED, READY, UPLOADED, COMPLETE };
static struct {
    bool open;
    enum Phase phase;
    Buffer slots[2];
    size_t count;
    UInt side;
    unsigned final;
    float *readback;
    int64_t bytes;
} batch;

static bool release_session(void) {
    bool ok = true;
    for (size_t i = 0; i < 2; ++i)
        if (batch.slots[i] && ReleaseMemObject(batch.slots[i])) ok = false;
    free(batch.readback);
    memset(&batch, 0, sizeof batch);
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

/* Internal error paths clear handles to avoid double release, but the
   owner must still observe a failed release before trying again. */
static void discard_session(void) {
    if (!release_session()) cleanup_failed = true;
}

bool th_user_close(void) {
    discard_session();
    const bool ok = !cleanup_failed;
    cleanup_failed = false;
    return ok;
}

static ThornResult unavailable(const char *what, Status code) {
    discard_session();
    snprintf(message, sizeof message, "%s (%d)", what, (int)code);
    return (ThornResult){false, message, strlen(message), NULL};
}

static ThornResult open_kernel(const char *code, const char *entry) {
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
    program = CreateProgramWithSource(context, 1, &code, NULL, &err);
    if (err || !program) return unavailable("cannot create GPU program", err);
    err = BuildProgram(program, 1, &device, "-cl-std=CL1.2", NULL, NULL);
    if (err) return unavailable("cannot build OpenCL 1.2 kernel", err);
    kernel = CreateKernel(program, entry, &err);
    if (err || !kernel) return unavailable("cannot create GPU kernel", err);
    snprintf(message, sizeof message, "OpenCL %s driver %s", name, driver);
    return (ThornResult){true, message, strlen(message), NULL};
}

ThornResult th_user_open(void) {
    discard_session();
    if (cleanup_failed)
        return (ThornResult){false, "GPU cleanup failed", sizeof("GPU cleanup failed")-1, NULL};
    return open_kernel(source, "heat");
}

static void release_output(const float *p) { free((void *)p); }

static ThornF32Result failed(const char *what, Status error) {
    snprintf(message, sizeof message, "%s (%d)", what, (int)error);
    return (ThornF32Result){false, {NULL, 0}, {message, strlen(message)}, NULL};
}

ThornF32Result th_user_dispatch(ThornF32View in, int64_t width, int64_t steps) {
    payload = 0;
    if (!kernel || batch.open) return failed("no active GPU session", 0);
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

static ThornResult batch_error(const char *why, Status status, bool dispose) {
    if (dispose) {
        /* A submitted command must finish (or report failure) before its
           storage is released. Never expose output from a failed session. */
        if (queue) Finish(queue);
        discard_session();
    }
    snprintf(message, sizeof message, "%s (%d)", why, (int)status);
    return (ThornResult){false, message, strlen(message), NULL};
}

ThornResult th_user_batch_open(void) {
    if (cleanup_failed) return batch_error("GPU batch cleanup failed", 0, false);
    if (module) return batch_error("GPU session already open", 0, false);
    ThornResult result = open_kernel(tray_source, "trays");
    batch.open = result.ok;
    return result;
}

ThornResult th_user_batch_reserve(int64_t side, int64_t trays) {
    if (!batch.open || batch.phase != UNRESERVED)
        return batch_error("batch reserve requires an open, empty session", 0, false);
    if (side < 3 || side > 256 || trays < 1 || trays > 512 || side*side*trays > 8388608)
        return batch_error("invalid tray shape or batch budget", 0, false);
    const size_t count = (size_t)(side*side*trays);
    const size_t bytes = count * sizeof(float);
    batch.readback = malloc(bytes);
    if (!batch.readback) return batch_error("batch readback allocation", 0, true);
    for (size_t i = 0; i < 2; ++i) {
        Status status;
        batch.slots[i] = CreateBuffer(context, READ_WRITE, bytes, NULL, &status);
        if (status || !batch.slots[i]) return batch_error("batch GPU allocation", status, true);
        size_t actual = 0;
        status = GetMemObjectInfo(batch.slots[i], MEM_SIZE, sizeof actual, &actual, NULL);
        if (status || actual != bytes) return batch_error("batch GPU size query", status, true);
    }
    batch.side = (UInt)side;
    batch.count = count;
    batch.bytes = (int64_t)(bytes*2);
    batch.phase = READY;
    return (ThornResult){.ok = true};
}

int64_t th_user_batch_bytes(void) { return batch.bytes; }

ThornResult th_user_batch_upload(ThornF32View input) {
    if (batch.phase != READY || !input.data || input.len != batch.count)
        return batch_error("batch upload requires a ready session and exact shape", 0, false);
    for (size_t i = 0; i < input.len; ++i)
        if (!(input.data[i] >= 0.0f && input.data[i] <= 1.0f))
            return batch_error("tray samples must lie in [0,1]", 0, false);
    Status status = EnqueueWriteBuffer(queue, batch.slots[0], BLOCKING, 0,
                                      input.len*sizeof(float), input.data, 0, NULL, NULL);
    if (status) return batch_error("batch GPU upload", status, true);
    batch.phase = UPLOADED;
    return (ThornResult){.ok = true};
}

/* The deadline is cooperative. No attempt to kill an in-flight command or
   promise a hard bound on time spent in a system/driver call. */
static bool time_left(int64_t start, int64_t ns) {
    if (!ns) return true;
    const int64_t now = th_user_now();
    return now >= start && now-start < ns;
}

ThornResult th_user_batch_run(int64_t steps, int64_t timeout_ms) {
    if (batch.phase != UPLOADED || steps < 1 || steps > 256 ||
        timeout_ms < 0 || timeout_ms > 86400000)
        return batch_error("batch run requires uploaded input and valid steps/deadline", 0, false);
    const int64_t start = timeout_ms ? th_user_now() : 0;
    const int64_t ns = timeout_ms * INT64_C(1000000);
    if (start < 0) return batch_error("batch clock unavailable", 0, true);
    Status status = SetKernelArg(kernel, 2, sizeof batch.side, &batch.side);
    if (status) return batch_error("batch GPU arguments", status, true);
    const size_t size[] = { batch.side, batch.side, batch.count / (batch.side*batch.side) };
    for (int64_t i = 0; i < steps; ++i) {
        if (!time_left(start, ns)) return batch_error("batch GPU deadline expired", 0, true);
        Buffer in = batch.slots[i%2], out = batch.slots[1-i%2];
        if ((status = SetKernelArg(kernel, 0, sizeof in, &in)) ||
            (status = SetKernelArg(kernel, 1, sizeof out, &out)))
            return batch_error("batch GPU arguments", status, true);
        status = EnqueueNDRangeKernel(queue, kernel, 3, NULL, size, NULL, 0, NULL, NULL);
        if (status) return batch_error("batch GPU dispatch", status, true);
    }
    status = Finish(queue);
    if (status) return batch_error("batch GPU synchronize", status, true);
    if (!time_left(start, ns)) return batch_error("batch GPU deadline expired", 0, true);
    batch.final = (unsigned)(steps%2);
    batch.phase = COMPLETE;
    return (ThornResult){.ok = true};
}

static ThornF32Result failed_read(const char *why, Status status) {
    ThornResult error = batch_error(why, status, true);
    return (ThornF32Result){false, {NULL, 0}, {error.data, error.len}, NULL};
}

ThornF32Result th_user_batch_read(void) {
    if (batch.phase != COMPLETE) return failed("batch read requires a completed dispatch", 0);
    Status status = EnqueueReadBuffer(queue, batch.slots[batch.final], BLOCKING, 0,
                                    batch.count*sizeof(float), batch.readback, 0, NULL, NULL);
    if (status) return failed_read("batch GPU readback", status);
    for (size_t i = 0; i < batch.count; ++i)
        if (!(batch.readback[i] >= 0.0f && batch.readback[i] <= 1.0f))
            return failed_read("batch GPU returned invalid samples", 0);
    batch.phase = READY;
    /* The native wrapper copies immediately. Retain storage only inside
       the session: the next read cannot mutate a returned Thorn list. */
    return (ThornF32Result){true, {batch.readback, batch.count}, {NULL, 0}, NULL};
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
