/* On Linux a child of the Python runner can retain a Python-sized
 * wait4 peak even if its executable uses almost no memory. Fork again
 * from this small, freshly exec'd process and time only its child. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

static uint64_t ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC,&t)) exit(2);
    return (uint64_t)t.tv_sec*1000000000u+(uint64_t)t.tv_nsec;
}
int main(int argc,char **argv) {
    if (argc<2) return 2;
    uint64_t start=ns();
    pid_t pid=fork();
    if (pid<0) return 2;
    if (!pid) { execv(argv[1],argv+1); _exit(127); }
    int status;
    struct rusage usage;
    while (wait4(pid,&status,0,&usage)<0) if (errno!=EINTR) return 2;
    uint64_t elapsed=ns()-start;
    if (!WIFEXITED(status) || WEXITSTATUS(status)) return 1;
    fprintf(stderr,"%llu %ld\n",(unsigned long long)elapsed,usage.ru_maxrss);
    return 0;
}
