/* Minimal dynamically loaded OpenCL 1.2 declarations. The example needs
   neither OpenCL headers nor an SDK at build time. ABI and constants:
   https://registry.khronos.org/OpenCL/specs/1.2/html/OpenCL_API.html */
#ifdef _WIN32
#include <windows.h>
#define API WINAPI
typedef HMODULE Module;
static Module load(void) {
    return LoadLibraryExW(L"OpenCL.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
}
#define sym GetProcAddress
#define unload FreeLibrary
#else
#include <dlfcn.h>
#define API
typedef void *Module;
static Module load(void) {
#ifdef __APPLE__
    return dlopen("/System/Library/Frameworks/OpenCL.framework/OpenCL", RTLD_NOW | RTLD_LOCAL);
#else
    return dlopen("libOpenCL.so.1", RTLD_NOW | RTLD_LOCAL);
#endif
}
#define sym dlsym
#define unload dlclose
#endif

typedef int32_t Status;
typedef uint32_t UInt;
typedef uint64_t Flags;
typedef struct _cl_platform_id *Platform;
typedef struct _cl_device_id *Device;
typedef struct _cl_context *Context;
typedef struct _cl_command_queue *Queue;
typedef struct _cl_program *Program;
typedef struct _cl_kernel *Kernel;
typedef struct _cl_mem *Buffer;
typedef struct _cl_event *Event;
typedef void (API *ErrorHandler)(const char *, const void *, size_t, void *);
typedef void (API *BuildHandler)(Program, void *);
enum {
    CONTEXT_PLATFORM = 0x1084,
    GPU_ONLY = 1u << 2,
    READ_WRITE = 1,
    BLOCKING = 1,
    DEVICE_NAME = 0x102B,
    MEM_SIZE = 0x1102,
    DRIVER_VERSION = 0x102D,
    DEVICE_ENDIAN_LITTLE = 0x1026
};

#define CL_PROCEDURES(P) \
    P(Status,GetPlatformIDs,(UInt, Platform *, UInt *)) \
    P(Status,GetDeviceIDs,(Platform, Flags, UInt, Device *, UInt *)) \
    P(Status,GetDeviceInfo,(Device, UInt, size_t, void *, size_t *)) \
    P(Context,CreateContext,(const intptr_t *, UInt, const Device *, ErrorHandler, void *, Status *)) \
    P(Queue,CreateCommandQueue,(Context, Device, Flags, Status *)) \
    P(Program,CreateProgramWithSource,(Context, UInt, const char **, const size_t *, Status *)) \
    P(Status,BuildProgram,(Program, UInt, const Device *, const char *, BuildHandler, void *)) \
    P(Kernel,CreateKernel,(Program, const char *, Status *)) \
    P(Buffer,CreateBuffer,(Context, Flags, size_t, void *, Status *)) \
    P(Status,GetMemObjectInfo,(Buffer, UInt, size_t, void *, size_t *)) \
    P(Status,SetKernelArg,(Kernel, UInt, size_t, const void *)) \
    P(Status,EnqueueWriteBuffer,(Queue, Buffer, UInt, size_t, size_t, const void *, UInt, const Event *, Event *)) \
    P(Status,EnqueueNDRangeKernel,(Queue, Kernel, UInt, const size_t *, const size_t *, const size_t *, UInt, const Event *, Event *)) \
    P(Status,EnqueueReadBuffer,(Queue, Buffer, UInt, size_t, size_t, void *, UInt, const Event *, Event *)) \
    P(Status,Finish,(Queue)) \
    P(Status,ReleaseMemObject,(Buffer)) \
    P(Status,ReleaseKernel,(Kernel)) \
    P(Status,ReleaseProgram,(Program)) \
    P(Status,ReleaseCommandQueue,(Queue)) \
    P(Status,ReleaseContext,(Context))

#define DECLARE(ret,name,params) typedef ret (API *Fn##name) params; static Fn##name name;
CL_PROCEDURES(DECLARE)
#undef DECLARE

static bool bind_opencl(Module m) {
#define BIND(ret,name,params) name = (Fn##name)sym(m,"cl" #name); if (!name) return false;
    CL_PROCEDURES(BIND)
#undef BIND
    return true;
}
#undef CL_PROCEDURES
