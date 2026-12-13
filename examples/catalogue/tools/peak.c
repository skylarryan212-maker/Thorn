/* Linux: isolate peak RSS of exactly the importer, not the Python driver. */
#include <stdio.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>

int main(int argc, char **argv) {
    if (argc<2) return 2;
    pid_t pid=fork();
    if (pid<0) return 3;
    if (!pid) {
        execv(argv[1],argv+1);
        _exit(127);
    }
    struct rusage usage;
    int status;
    if (wait4(pid,&status,0,&usage)!=pid || !WIFEXITED(status)) return 4;
    if (WEXITSTATUS(status)) return WEXITSTATUS(status);
    printf("peak_kib %ld\n",usage.ru_maxrss);
    return 0;
}
