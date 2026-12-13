/* A test-only driver for the real host code. A CPU-only first platform,
   a GPU on the second and two tiny buffers; no system loader or hardware.
   This exercises transfer and failure handling, NOT the OpenCL C kernel. */
static int objects[3], released, dispatched, finished;
static float cells[2][9];
static Buffer buffers[2];
static size_t allocated;
static bool simulate(const char *step) {
    const char *op = getenv("THORN_TEST_CL");
    return op && !strcmp(op, step);
}
static Status platforms_for_test(Platform *out, UInt *count) {
    *count = 2;
    out[0] = (Platform)&objects[0];
    out[1] = (Platform)&objects[1];
    return 0;
}
static Status devices_for_test(Platform platform, Device *device) {
    if (platform != (Platform)&objects[1]) return -1;
    *device = (Device)&objects[2];
    return 0;
}
static Status info_for_test(UInt key, void *out) {
    if (key == DEVICE_ENDIAN_LITTLE) *(UInt *)out = 1;
    else strcpy(out, "mock");
    return 0;
}
static Context context_for_test(const intptr_t *props, const Device *devices, Status *err) {
    if (!props || props[0] != 0x1084 ||
        props[1] != (intptr_t)&objects[1] || props[2] || *devices != (Device)&objects[2]) {
        *err = -32;
        return NULL;
    }
    *err = 0;
    return (Context)&objects[0];
}
static Buffer allocate_for_test(size_t bytes, Status *err) {
    if (bytes != sizeof cells[0] || allocated == 2) abort();
    *err = 0;
    return (Buffer)cells[allocated++];
}
static Status argument_for_test(UInt slot, const void *value) {
    if (slot < 2) buffers[slot] = *(const Buffer *)value;
    else if (slot != 2 || *(const UInt *)value != 3) abort();
    return 0;
}
static Status step_for_test(size_t count) {
    if (count != 9 || buffers[0] == buffers[1]) abort();
    if (++dispatched == 2 && simulate("dispatch")) return -5;
    const float *src = (const float *)buffers[0];
    float *dst = (float *)buffers[1];
    memcpy(dst, src, sizeof cells[0]);
    dst[4] = src[4]*0.5f + ((src[1]+src[7])+(src[3]+src[5]))*0.125f;
    return 0;
}
static Status transfer_for_test(UInt blocking, void *dst, const void *src, size_t n) {
    if (!blocking || n != sizeof cells[0]) abort();
    memcpy(dst, src, n);
    /* Corrupt an outer cell, not the center printed in the summary. */
    if (simulate("mismatch")) ((float *)dst)[0] = 2.0f;
    return 0;
}
static Status release_for_test(Buffer buf) {
    if (buf == (Buffer)cells[0]) released |= 1;
    else if (buf == (Buffer)cells[1]) released |= 2;
    else abort();
    if (simulate("dispatch") && !finished) abort();
    return simulate("release") ? -5 : 0;
}

#undef unload
#define load() ((Module)&objects[0])
#define unload(m) do { if (allocated && released != 3) abort(); } while (0)
#define bind_opencl(m) true
#define GetPlatformIDs(n,p,c) platforms_for_test(p,c)
#define GetDeviceIDs(p,t,n,d,c) devices_for_test(p,d)
#define GetDeviceInfo(d,k,n,p,c) info_for_test(k,p)
#define CreateContext(p,n,d,h,u,e) context_for_test(p,d,e)
#define CreateCommandQueue(c,d,f,e) ((Queue)c)
#define CreateProgramWithSource(c,n,s,l,e) ((Program)c)
#define BuildProgram(...) 0
#define CreateKernel(p,n,e) ((Kernel)p)
#define CreateBuffer(c,f,n,p,e) allocate_for_test(n,e)
#define GetMemObjectInfo(b,k,n,v,z) (*(v) = sizeof cells[0], 0)
#define EnqueueWriteBuffer(q,b,f,o,n,d,...) transfer_for_test(f,b,d,n)
#define SetKernelArg(k,i,n,v) argument_for_test(i,v)
#define EnqueueNDRangeKernel(q,k,d,o,n,...) step_for_test(*(n))
#define EnqueueReadBuffer(q,b,f,o,n,d,...) transfer_for_test(f,d,b,n)
#define Finish(q) (finished = 1, 0)
#define ReleaseMemObject(b) release_for_test(b)
#define ReleaseKernel(k) 0
#define ReleaseProgram(p) 0
#define ReleaseCommandQueue(q) 0
#define ReleaseContext(c) 0
