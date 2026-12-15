/* Single-owner, bounded, regular-file input only. The collector does not
   use stdin, a terminal, a serial port, or a live network feed. */
#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#endif
#include "thorn.h"
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#ifdef _WIN32
#include <io.h>
#include <windows.h>
#else
#include <sys/stat.h>
#include <unistd.h>
#endif

enum { PATH_LIMIT = 4095, MAX_LINE = 103, FILE_BUFFER = 4096 };
static FILE *input;
static char cache[FILE_BUFFER];
static char record[MAX_LINE];

bool th_user_arguments_supported(void) {
#ifdef _WIN32
    /* The generated main receives narrow CRT argv. Check the original
       UTF-16 command line before using possibly lossy argv for I/O. */
    const wchar_t *arg=GetCommandLineW();
    if (!arg) return false;
    for (; *arg; ++arg) if ((unsigned)*arg>0x7f) return false;
#endif
    return true;
}

bool th_user_open_input(ThornView path) {
    if (input || !path.len || path.len > PATH_LIMIT || memchr(path.data, 0, path.len))
        return false;
#ifdef _WIN32
    /* Exclude UNC/device namespaces. Do not open a named device and only
       discover its type after a blocking read. */
    if (path.len > 1 && (path.data[0]=='/' || path.data[0]=='\\')
                     && (path.data[1]=='/' || path.data[1]=='\\'))
        return false;
    wchar_t name[PATH_LIMIT+1];
    int n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,path.data,(int)path.len,name,PATH_LIMIT);
    if (!n) return false;
    name[n]=0;
    DWORD attr=GetFileAttributesW(name);
    if (attr==INVALID_FILE_ATTRIBUTES || (attr&(FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_DEVICE |
                                                FILE_ATTRIBUTE_REPARSE_POINT)))
        return false;
    int fd=_wopen(name,_O_RDONLY|_O_BINARY|_O_NOINHERIT);
    if (fd<0) return false;
    if (GetFileType((HANDLE)_get_osfhandle(fd))!=FILE_TYPE_DISK) {
        _close(fd);
        return false;
    }
    FILE *file=_fdopen(fd,"rb");
    if (!file) { _close(fd); return false; }
#else
    char name[PATH_LIMIT+1];
    memcpy(name,path.data,path.len);
    name[path.len]=0;
    struct stat info;
    if (stat(name,&info) || !S_ISREG(info.st_mode)) return false;
    int fd=open(name,O_RDONLY|O_NONBLOCK|O_CLOEXEC|O_NOCTTY);
    if (fd<0) return false;
    if (fstat(fd,&info) || !S_ISREG(info.st_mode)) { close(fd); return false; }
    FILE *file=fdopen(fd,"rb");
    if (!file) { close(fd); return false; }
#endif
    if (setvbuf(file,cache,_IOFBF,sizeof cache)) { fclose(file); return false; }
    input=file;
    return true;
}

static ThornResult error(const char *reason) {
    return (ThornResult){false,reason,strlen(reason),NULL};
}

ThornResult th_user_read_line(int64_t limit) {
    if (!input || limit<1 || limit>MAX_LINE) return error("invalid collector read");
    size_t used=0;
    while (used<(size_t)limit) {
        int next=fgetc(input);
        if (next==EOF) {
            if (ferror(input)) return error("input I/O failed");
            if (used) return error("expected LF before end of input");
            return (ThornResult){true,"",0,NULL};
        }
        record[used++]=(char)next;
        if (next=='\n') return (ThornResult){true,record,used,NULL};
    }
    return error("record exceeds the configured byte limit");
}

bool th_user_close_input(void) {
    if (!input) return false;
    FILE *file=input;
    input=NULL;
    return fclose(file)==0;
}
