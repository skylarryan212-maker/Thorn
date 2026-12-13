
/* Optional std.stream. Single owner thread; workers cannot call the host.
   IDs denote open streams, never pointers or reusable slot numbers. */
#include <fcntl.h>
#ifdef _WIN32
#include <io.h>
#endif
enum { TH_FILES = 32, TH_CHUNK = 65536 };
typedef struct {
    FILE *file;
    int64_t id;
    bool writing;
    bool failed;
} ThFile;
static ThFile th_files[TH_FILES];
static int64_t th_serial;

static ThFile *th_file(int64_t id) {
    for (size_t i=0; i<TH_FILES; ++i)
        if (th_files[i].file && th_files[i].id==id) return &th_files[i];
    return NULL;
}

static FILE *th_open_file(ThornView path, int64_t mode) {
    if (mode==2) {
        /* Isolate lifetime; do not mix with another stdin reader. */
#ifdef _WIN32
        int fd=_dup(_fileno(stdin));
        if (fd<0) return NULL;
        if (_setmode(fd,_O_BINARY)<0) { _close(fd); return NULL; }
        FILE *in=_fdopen(fd,"rb");
        if (!in) _close(fd);
#else
        int fd=dup(STDIN_FILENO);
        if (fd<0) return NULL;
        FILE *in=fcntl(fd,F_SETFD,FD_CLOEXEC)<0 ? NULL : fdopen(fd,"rb");
        if (!in) close(fd);
#endif
        return in;
    }
    if (!path.len || path.len>4095 || memchr(path.data,0,path.len)) return NULL;
#ifdef _WIN32
    wchar_t name[4096];
    int count=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path.data,(int)path.len,name,4095);
    if (!count) return NULL;
    name[count]=0;
    int flags=_O_BINARY|_O_NOINHERIT|(mode ? _O_WRONLY|_O_CREAT|_O_EXCL : _O_RDONLY);
    int fd=_wopen(name,flags,0600);
    if (fd<0) return NULL;
    FILE *f=_fdopen(fd,mode ? "wb" : "rb");
    if (!f) _close(fd);
#else
    char name[4096];
    memcpy(name,path.data,path.len);
    name[path.len]=0;
    int fd=open(name,O_CLOEXEC|(mode ? O_WRONLY|O_CREAT|O_EXCL : O_RDONLY),0600);
    if (fd<0) return NULL;
    FILE *f=fdopen(fd,mode ? "wb" : "rb");
    if (!f) close(fd);
#endif
    return f;
}

ThornResult th_host_stream_open(ThornView path, int64_t mode) {
    if (mode<0 || mode>2 || th_serial==INT64_MAX) return problem("invalid stream request");
    for (size_t i=0; i<TH_FILES; ++i) {
        if (th_files[i].file) continue;
        FILE *file=th_open_file(path,mode);
        if (!file) return problem(mode==1 ? "cannot create a new file" : "cannot open input");
        th_files[i]=(ThFile){file,++th_serial,mode==1,false};
        static char token[32];
        snprintf(token,sizeof token,"%lld",(long long)th_serial);
        return (ThornResult){true,token,strlen(token),NULL};
    }
    return problem("at most 32 open streams");
}

static void th_free_bytes(const uint8_t *p) { free((void *)p); }
static ThornU8Result th_read_error(ThFile *f, uint8_t *p, const char *msg) {
    if (f) f->failed=true;
    free(p);
    return (ThornU8Result){false,{NULL,0},{msg,strlen(msg)},NULL};
}

ThornU8Result th_host_stream_read(int64_t id, int64_t n, int64_t mode) {
    ThFile *f=th_file(id);
    if (!f || f->writing || f->failed)
        return th_read_error(NULL,NULL,"not an open, healthy input stream");
    if (n<1 || n>TH_CHUNK || mode<0 || mode>2)
        return th_read_error(NULL,NULL,"expected 1..65536 bytes");
    size_t max=(size_t)n, len=0;
    size_t capacity=mode==2 && max>256 ? 256 : max+3;
    uint8_t *data=malloc(capacity);
    if (!data) return th_read_error(f,NULL,"stream allocation failed");
    if (mode==2) {
        while (len<max) {
            int c=fgetc(f->file);
            if (c==EOF) break;
            if (len==capacity) {
                capacity=capacity*2>max ? max : capacity*2;
                uint8_t *p=realloc(data,capacity);
                if (!p) return th_read_error(f,data,"stream allocation failed");
                data=p;
            }
            data[len++]=(uint8_t)c;
            if (c=='\n') break;
        }
        if (len && data[len-1]!='\n' && !ferror(f->file))
            return th_read_error(f,data,len==max ? "line limit exceeded" : "truncated line: expected LF");
    } else {
        len=fread(data,1,max,f->file);
        /* Text chunks may finish one scalar crossing the requested byte
           count. The Thorn decoder checks the complete result strictly. */
        if (mode==1 && len==max) {
            size_t start=len-1;
            while (start && (data[start]&192)==128 && len-start<4) --start;
            uint8_t b=data[start];
            size_t width=b<194 || b>244 ? 1 : b<224 ? 2 : b<240 ? 3 : 4;
            while (len-start<width) {
                int c=fgetc(f->file);
                if (c==EOF) break;
                data[len++]=(uint8_t)c;
            }
        }
    }
    if (ferror(f->file)) return th_read_error(f,data,"input read failed");
    return (ThornU8Result){true,{data,len},{NULL,0},th_free_bytes};
}

ThornResult th_host_stream_write(int64_t id, ThornU8View chunk) {
    ThFile *f=th_file(id);
    if (!f || !f->writing || f->failed) return problem("not an open, healthy output stream");
    if (chunk.len>TH_CHUNK) return problem("write exceeds 65536 bytes");
    if (chunk.len && fwrite(chunk.data,1,chunk.len,f->file)!=chunk.len) {
        f->failed=true;
        return problem("output write failed");
    }
    return (ThornResult){true,"",0,NULL};
}

ThornResult th_host_stream_close(int64_t id) {
    ThFile *f=th_file(id);
    if (!f) return problem("stream not open");
    int status=fclose(f->file);
    bool failed=f->failed && f->writing;
    *f=(ThFile){0};
    if (status || failed) return problem("I/O failed; check saved data");
    return (ThornResult){true,"",0,NULL};
}
