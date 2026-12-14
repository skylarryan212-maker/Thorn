/* A test-only driver for the real host code. A CPU-only first platform,
   a GPU on the second and two tiny buffers; no system loader or hardware.
   This exercises transfer and failure handling, NOT the OpenCL C kernel. */
static int objects[3], released, dispatched, finished;
static float cells[2][81];
static Buffer buffers[2];
static size_t allocated, values;
static UInt width;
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
static Kernel kernel_for_test(Program program, Status *err) {
    if (simulate("setup") || simulate("setup_release")) {
        *err = -5;
        return NULL;
    }
    *err = 0;
    return (Kernel)program;
}
static Buffer allocate_for_test(size_t bytes, Status *err) {
    if (bytes < 9*sizeof(float) || bytes > sizeof cells[0] ||
        bytes%(9*sizeof(float)) || allocated == 2) abort();
    if (allocated == 1 && (simulate("reserve") || simulate("reserve_release"))) {
        *err = -5;
        return NULL;
    }
    values = bytes/sizeof(float);
    *err = 0;
    return (Buffer)cells[allocated++];
}
static Status argument_for_test(UInt slot, const void *value) {
    if (slot < 2) buffers[slot] = *(const Buffer *)value;
    else if (slot == 2 && *(const UInt *)value == 3) width = *(const UInt *)value;
    else abort();
    return 0;
}
static Status step_for_test(UInt dims, const size_t *global) {
    const size_t count = dims == 3 ? global[0]*global[1]*global[2] : global[0];
    if (!width || count != values || buffers[0] == buffers[1]) abort();
    if (dims == 3 && (global[0] != width || global[1] != width)) abort();
    finished = 0;
    if (++dispatched == 2 && (simulate("dispatch") || simulate("dispatch_release"))) return -5;
    const float *src = (const float *)buffers[0];
    float *dst = (float *)buffers[1];
    memcpy(dst, src, values*sizeof(float));
    for (size_t i = 4; i < count; i += 9)
        dst[i] = src[i]*0.5f + ((src[i-1]+src[i+1])+(src[i-3]+src[i+3]))*0.125f;
    return 0;
}
static Status transfer_for_test(UInt blocking, void *dst, const void *src, size_t n, bool is_read) {
    if (!blocking || n != values*sizeof(float)) abort();
    if (is_read && simulate("readback")) return -5;
    if (!is_read && simulate("upload")) return -5;
    memcpy(dst, src, n);
    /* Corrupt an outer cell, not the center printed in the summary. */
    if (is_read && simulate("mismatch")) ((float *)dst)[0] = 2.0f;
    return 0;
}
static Status release_for_test(Buffer buf) {
    int slot = buf == (Buffer)cells[0] ? 1 : buf == (Buffer)cells[1] ? 2 : 0;
    if (!slot || (released & slot)) abort();
    released |= slot;
    if ((simulate("dispatch") || simulate("dispatch_release")) && !finished) abort();
    return (simulate("release") || simulate("dispatch_release") || simulate("reserve_release")) ? -5 : 0;
}
static Status release_context_for_test(Context context) {
    if (context != (Context)&objects[0]) abort();
    return simulate("setup_release") ? -5 : 0;
}
static void unload_for_test(void) {
    if (released != (1 << allocated)-1) abort();
    released = dispatched = finished = width = 0;
    allocated = values = 0;
}
static Status finish_for_test(void) {
    finished = 1;
    if (simulate("timeout")) {
        int64_t start = th_user_now();
        // A bounded, test-only slow device fence. Check the clock can run.
        for (unsigned i = 0; i < 2000000; ++i) {
            int64_t now = th_user_now();
            if (start < 0 || now < start) abort();
            if (now-start >= 10000000) return 0;
        }
        abort();
    }
    return simulate("sync") ? -5 : 0;
}

#undef unload
#define load() ((Module)&objects[0])
#define unload(m) unload_for_test()
#define bind_opencl(m) true
#define GetPlatformIDs(n,p,c) platforms_for_test(p,c)
#define GetDeviceIDs(p,t,n,d,c) devices_for_test(p,d)
#define GetDeviceInfo(d,k,n,p,c) info_for_test(k,p)
#define CreateContext(p,n,d,h,u,e) context_for_test(p,d,e)
#define CreateCommandQueue(c,d,f,e) ((Queue)c)
#define CreateProgramWithSource(c,n,s,l,e) ((Program)c)
#define BuildProgram(...) 0
#define CreateKernel(p,n,e) kernel_for_test(p,e)
#define CreateBuffer(c,f,n,p,e) allocate_for_test(n,e)
#define GetMemObjectInfo(b,k,n,v,z) (*(v) = values*sizeof(float), 0)
#define EnqueueWriteBuffer(q,b,f,o,n,d,...) transfer_for_test(f,b,d,n,false)
#define SetKernelArg(k,i,n,v) argument_for_test(i,v)
#define EnqueueNDRangeKernel(q,k,d,o,n,...) step_for_test(d,n)
#define EnqueueReadBuffer(q,b,f,o,n,d,...) transfer_for_test(f,d,b,n,true)
#define Finish(q) finish_for_test()
#define ReleaseMemObject(b) release_for_test(b)
#define ReleaseKernel(k) 0
#define ReleaseProgram(p) 0
#define ReleaseCommandQueue(q) 0
#define ReleaseContext(c) release_context_for_test(c)
