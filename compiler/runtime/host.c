/* Compiler-owned synchronous OS primitives. No shell or background jobs. */
#include "thorn.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <time.h>
#ifdef _WIN32
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#else
#include <spawn.h>
#include <sys/wait.h>
#include <unistd.h>
#ifdef __APPLE__
#include <crt_externs.h>
#define TH_ENV (*_NSGetEnviron())
#else
extern char **environ;
#define TH_ENV environ
#endif
#endif

#ifdef _WIN32
int64_t th_host_unix_ms(void) {
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    ULARGE_INTEGER t;
    t.LowPart=ft.dwLowDateTime;
    t.HighPart=ft.dwHighDateTime;
    return (int64_t)(t.QuadPart/10000)-INT64_C(11644473600000);
}
int64_t th_host_steady_ms(void) { return (int64_t)GetTickCount64(); }
int64_t th_host_pause_ms(int64_t ms) {
    if (ms<0 || ms>86400000) return -1;
    Sleep((DWORD)ms);
    return 0;
}

/* Quote for the standard Windows C argv convention. Backslashes double
   before quotes and at the closing quote; spaces never join arguments. */
int64_t th_host_execute(ThornView v) {
    if (!v.len || !*v.data || v.len > 131072) return -1;
    int n=MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,v.data,(int)v.len,NULL,0);
    if (n<=0 || n>=32767) return -1;
    wchar_t *args=calloc((size_t)n+2,sizeof *args);
    wchar_t *cmd=calloc((size_t)n*4+6,sizeof *cmd);
    int64_t status=-1;
    if (!args || !cmd || MultiByteToWideChar(CP_UTF8,MB_ERR_INVALID_CHARS,v.data,(int)v.len,args,n)!=n) goto done;
    size_t w=0;
    for(int at=0;at<=n;) {
        if (at) cmd[w++]=L' ';
        cmd[w++]=L'"';
        size_t slash=0;
        while(args[at]) {
            wchar_t c=args[at++];
            if (c==L'\\') { slash++; continue; }
            size_t count=c==L'"'?slash*2+1:slash;
            for(size_t i=0;i<count;++i) cmd[w++]=L'\\';
            slash=0; cmd[w++]=c;
        }
        for(size_t i=0;i<slash*2;++i) cmd[w++]=L'\\';
        cmd[w++]=L'"';
        ++at;
    }
    if(w>=32767) goto done;
    STARTUPINFOW start={0};
    start.cb=sizeof start;
    PROCESS_INFORMATION proc={0};
    if (!CreateProcessW(NULL,cmd,NULL,NULL,FALSE,0,NULL,NULL,&start,&proc)) goto done;
    DWORD code;
    if (WaitForSingleObject(proc.hProcess,INFINITE)==WAIT_OBJECT_0 &&
        GetExitCodeProcess(proc.hProcess,&code)) status=(int64_t)code;
    CloseHandle(proc.hThread);
    CloseHandle(proc.hProcess);
done:
    free(cmd); free(args);
    return status;
}
#else
static int64_t th_clock(clockid_t id) {
    struct timespec t;
    if (clock_gettime(id,&t) || t.tv_sec<0 || t.tv_sec>(INT64_MAX-999)/1000) return -1;
    return (int64_t)t.tv_sec*1000+t.tv_nsec/1000000;
}
int64_t th_host_unix_ms(void) { return th_clock(CLOCK_REALTIME); }
int64_t th_host_steady_ms(void) { return th_clock(CLOCK_MONOTONIC); }
int64_t th_host_pause_ms(int64_t ms) {
    if (ms<0 || ms>86400000) return -1;
    struct timespec t={.tv_sec=ms/1000,.tv_nsec=(ms%1000)*1000000};
    while(nanosleep(&t,&t)) if(errno!=EINTR) return -1;
    return 0;
}
int64_t th_host_execute(ThornView v) {
    if (!v.len || !*v.data || v.len>SIZE_MAX-1) return -1;
    char *copy=malloc(v.len+1);
    if (!copy) return -1;
    memcpy(copy,v.data,v.len); copy[v.len]=0;
    char *args[1025]={copy};
    size_t n=1;
    for (size_t i=0;i<v.len;++i) {
        if (copy[i]) continue;
        if (n>=1024) { free(copy); return -1; }
        args[n++]=copy+i+1;
    }
    pid_t pid;
    int err=posix_spawnp(&pid,args[0],NULL,NULL,args,TH_ENV);
    free(copy);
    if (err) return -1;
    int status;
    while(waitpid(pid,&status,0)<0) if(errno!=EINTR) return -1;
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128+WTERMSIG(status);
    return -1;
}
#endif
