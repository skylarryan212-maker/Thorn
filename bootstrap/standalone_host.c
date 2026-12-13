/* Linux host for the independent compiler. The Thorn route() entry
 * supplies the OS plan (not a command line); no shell or Rust driver.
 * Keep the header directory beside this executable, not relative to the
 * user's program or the working directory. */
#define _GNU_SOURCE
#define THORN_SOURCE_IO 1
#define main boot_emit_standalone
#include "engine.c"
#undef main
#include <sys/stat.h>
#include <sys/wait.h>
#include <dirent.h>
#include <unistd.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>

static void host_error(const char *what) {
    perror(what);
    exit(1);
}
static Str field(B plan, int64_t pos) {
    if (pos<0 || pos>=b_len(plan)) rt_panic(1,"incomplete host plan");
    return plan.box->items[pos].s;
}
static char *host_string(B plan, int64_t pos) {
    Str s=field(plan,pos);
    const char *p=str_ptr(s);
    size_t n=(size_t)str_bytes(s);
    if (memchr(p,0,n)) rt_panic(1,"NUL in host argument");
    char *v=strndup(p,n);
    if (!v) host_error("strndup");
    return v;
}
static int write_new(const char *path, Str s) {
    FILE *f=fopen(path,"wbx");
    if (!f) return -1;
    size_t n=(size_t)str_bytes(s), count=fwrite(str_ptr(s),1,n,f);
    int result=fclose(f);
    return count==n && !result ? 0 : -1;
}
static int call_process(char **argsv) {
    fflush(NULL);
    pid_t pid=fork();
    if (pid<0) return 1;
    if (!pid) { execvp(argsv[0],argsv); perror(argsv[0]); _exit(127); }
    int status;
    while (waitpid(pid,&status,0)<0) if (errno!=EINTR) return 1;
    return WIFEXITED(status) ? WEXITSTATUS(status) : 1;
}
static void add_path(char *dst, const char *dir, const char *leaf) {
    int n=snprintf(dst,PATH_MAX,"%s/%s",dir,leaf);
    if (n<0 || n>=PATH_MAX) { errno=ENAMETOOLONG; host_error("file path"); }
}
static void compiler_directory(char *include) {
    ssize_t n=readlink("/proc/self/exe",include,PATH_MAX);
    if (n<0 || n>=PATH_MAX) host_error("compiler location");
    include[n]=0;
    char *last=strrchr(include,'/');
    if (!last) rt_panic(1,"missing compiler directory");
    last[1]=0;
}
/* Rebuilding identical bytes is idempotent. For a different binary
 * require a fresh output location. Never truncate an existing inode,
 * follow an output symlink or replace a source/module with a binary. */
static bool identical_file(const char *fresh, const char *existing) {
    int fd=open(existing,O_RDONLY|O_NONBLOCK|O_NOFOLLOW);
    if (fd<0) return false;
    struct stat st;
    if (fstat(fd,&st) || !S_ISREG(st.st_mode) || st.st_nlink!=1) { close(fd); return false; }
    int source=open(fresh,O_RDONLY|O_NOFOLLOW);
    if (source<0) { close(fd); return false; }
    bool same=false;
    char before[8192],after[8192];
    for (;;) {
        ssize_t n=read(source,before,sizeof before);
        if (n<0 || read(fd,after,sizeof after)!=n) break;
        if (!n) { same=true; break; }
        if (memcmp(before,after,(size_t)n)) break;
    }
    close(source);
    close(fd);
    return same;
}
static int invoke(Str code, const char *output, B plan, int64_t nargs, bool launch) {
    char include[PATH_MAX],temp[PATH_MAX],file[PATH_MAX],exe[PATH_MAX];
    compiler_directory(include);
    if (output) {
        /* Staging alongside the executable permits non-replacing install
         * even when the destination and TMPDIR are different volumes. */
        char *parent=strdup(output);
        if (!parent) host_error("strdup");
        char *p=strrchr(parent,'/');
        if (p) p[1]=0;
        if (p && !strcmp(parent,"target/") && mkdir(parent,0700) && errno!=EEXIST)
            host_error(parent);
        add_path(temp,p?parent:".",".thorn-build-XXXXXX");
        free(parent);
    } else {
        const char *dir=getenv("TMPDIR");
        add_path(temp,dir && *dir?dir:"/tmp","thorn-run-XXXXXX");
    }
    if (!mkdtemp(temp)) host_error("temporary directory");
    add_path(file,temp,"app.c");
    add_path(exe,temp,"app");
    int status=1;
    if (write_new(file,code)) {
        perror("writing generated C");
    } else {
        char host[PATH_MAX];
        char *cc[18]={"gcc","-I",include,"-std=gnu11","-O1","-ffp-contract=off",
                      "-DTHORN_PLAIN_MALLOC=1",file};
        int j=8;
        /* The compiler places a single fixed-format ABI marker at the
           beginning of its generated translation unit. Never interpret
           the marker as a path, argument list, or linker flag. */
        const char *bytes=str_ptr(code);
        if (str_bytes(code)>=10 && !memcmp(bytes,"/*abi:",6) && !memcmp(bytes+8,"*/",2)) {
            if (bytes[6]=='u') cc[j++]="native/bridge.c";
            if (bytes[7]=='h' || bytes[7]=='t') {
                if (bytes[7]=='t') cc[j++]="-pthread";
                add_path(host,include,bytes[7]=='t'?"host_task.c":"host.c");
                cc[j++]=host;
            }
        }
        cc[j++]="-lm"; cc[j++]="-ldl"; cc[j++]="-o"; cc[j++]=exe;
        status=call_process(cc);
        if (!status && output) {
            if (link(exe,output) && (errno!=EEXIST || !identical_file(exe,output))) {
                fprintf(stderr,"cannot replace %s; pass -o with a fresh output name\n",output);
                status=1;
            }
        } else if (!status && launch) {
            char **av=calloc((size_t)nargs+2,sizeof(*av));
            if (!av) host_error("calloc");
            av[0]=exe;
            for (int64_t i=0;i<nargs;++i) av[1+i]=host_string(plan,2+i);
            status=call_process(av);
            for (int64_t i=0;i<nargs;++i) free(av[1+i]);
            free(av);
        }
    }
    unlink(exe);
    unlink(file);
    rmdir(temp);
    return status;
}
/* Enumerate only ordinary project-owned sources. A nested manifest
 * starts a different package: formatting the parent never enters it. */
static void sources_under(B *entries, const char *dir, int depth) {
    if (depth > 128) rt_panic(1,"project directory too deep");
    struct stat st;
    if (lstat(dir,&st)) { if (!depth && errno==ENOENT) return; host_error(dir); }
    if (!S_ISDIR(st.st_mode)) rt_panic(1,"expected real project directory");
    char path[PATH_MAX];
    add_path(path,dir,"thorn.toml");
    if (!lstat(path,&st)) return;
    if (errno!=ENOENT) host_error(path);
    DIR *d=opendir(dir);
    if (!d) host_error(dir);
    for (;;) {
        errno=0;
        struct dirent *e=readdir(d);
        if (!e) { if (errno) host_error(dir); break; }
        if (e->d_name[0]=='.') continue;
        add_path(path,dir,e->d_name);
        if (lstat(path,&st)) host_error(path);
        if (S_ISDIR(st.st_mode)) { sources_under(entries,path,depth+1); continue; }
        if (!S_ISREG(st.st_mode)) rt_panic(1,"not a regular file in project");
        size_t n=strlen(path);
        if (n>3 && !strcmp(path+n-3,".th")) {
            B_LOCAL name=b_s(str_new(path,(int64_t)n));
            b_push(entries,name);
        }
    }
    if (closedir(d)) host_error(dir);
}
static int replace_source(const char *path, Str before, Str after) {
    struct stat st;
    if (lstat(path,&st) || !S_ISREG(st.st_mode) || st.st_size!=str_bytes(before)) return 1;
    FILE *f=fopen(path,"rb");
    if (!f) return 1;
    char buf[8192];
    size_t at=0,n=(size_t)st.st_size;
    while (at<n) {
        size_t count=n-at<sizeof buf?n-at:sizeof buf;
        if (fread(buf,1,count,f)!=count || memcmp(buf,str_ptr(before)+at,count)) break;
        at+=count;
    }
    int failure=at!=n || fgetc(f)!=EOF || ferror(f);
    if (fclose(f) || failure) return 1;
    char temp[PATH_MAX];
    int m=snprintf(temp,sizeof temp,"%s.thorn-tmp-XXXXXX",path);
    if (m<0 || (size_t)m>=sizeof temp) return 1;
    int fd=mkstemp(temp);
    if (fd<0) return 1;
    f=fdopen(fd,"wb");
    if (!f) { close(fd); unlink(temp); return 1; }
    n=(size_t)str_bytes(after);
    failure=fwrite(str_ptr(after),1,n,f)!=n || fchmod(fd,st.st_mode&0777);
    if (fclose(f) || failure || rename(temp,path)) { unlink(temp); return 1; }
    return 0;
}
/* The project graph and package policies live in Thorn. It can request
 * only a real local directory with a regular manifest and source files.
 * Entries are paths, not code or executable build hooks. */
static void ordinary_name(B *entries, const char *path, bool optional) {
    struct stat st;
    if (lstat(path,&st)) {
        if (optional && errno==ENOENT) return;
        host_error(path);
    }
    if (!S_ISREG(st.st_mode)) rt_panic(1,"expected a regular manifest or lock");
    B_LOCAL name=b_s(str_new(path,(int64_t)strlen(path)));
    b_push(entries,name);
}
static void catalog(B *entries, const char *dir) {
    if (!*dir) {
        ordinary_name(entries,"thorn.toml",false);
        ordinary_name(entries,"thorn.lock",true);
        sources_under(entries,"src",0);
        sources_under(entries,"tests",0);
        return;
    }
    char path[PATH_MAX];
    if (strlen(dir)>=sizeof path) rt_panic(1,"dependency path too long");
    size_t i=0;
    for (;;) {
        char c=dir[i];
        if (c=='/' || c==0) {
            if (i==0 || dir[i-1]=='/') rt_panic(1,"empty dependency component");
            path[i]=0;
            struct stat st;
            if (lstat(path,&st) || !S_ISDIR(st.st_mode)) rt_panic(1,"expected real dependency directory");
            if (!c) break;
        } else if (!(c>='A' && c<='Z') && !(c>='a' && c<='z') &&
                   !(c>='0' && c<='9') && c!='_' && c!='-') {
            rt_panic(1,"invalid local package directory");
        }
        path[i++]=c;
    }
    add_path(path,dir,"thorn.toml");
    ordinary_name(entries,path,false);
    add_path(path,dir,"src");
    sources_under(entries,path,0);
}
static int publish_lock(B plan, bool update) {
    Str next=field(plan,1);
    if (update) {
        Str previous=field(plan,2),before=field(plan,3),after=field(plan,4);
        if (str_bytes(after) && replace_source("thorn.toml",before,after)) return 1;
        if (!str_bytes(previous)) {
            if (write_new("thorn.lock",next)) return 1;
        } else if (str_bytes(previous)!=str_bytes(next) ||
                   memcmp(str_ptr(previous),str_ptr(next),(size_t)str_bytes(next))) {
            if (replace_source("thorn.lock",previous,next)) return 1;
        }
    }
    size_t n=(size_t)str_bytes(next);
    return fwrite(str_ptr(next),1,n,stdout)!=n || fflush(stdout);
}
/* A package is a bounded stream of big-endian u64-length UTF-8
 * records. No archive entry is treated as a filesystem pathname. */
#ifndef B_HAS_ABI
#include "thorn.h"
#include "thorn_copy.h"
#endif
static void records(B *entries, const char *path) {
    struct stat st;
    if (lstat(path,&st) || !S_ISREG(st.st_mode) || st.st_size<=0 || st.st_size>8388608)
        rt_panic(1,"expected a regular package image of at most 8 MiB");
    FILE *f=fopen(path,"rb");
    if (!f) host_error(path);
    uint64_t left=(uint64_t)st.st_size;
    while (left) {
        unsigned char prefix[8];
        if (left<8 || b_len(*entries)>=2049 || fread(prefix,1,8,f)!=8)
            rt_panic(1,"invalid source package record");
        uint64_t n=0;
        for (int i=0;i<8;++i) n=n*256+prefix[i];
        left-=8;
        if (n>left) rt_panic(1,"invalid source package length");
        unsigned char *text=malloc((size_t)n+1);
        if (!text) host_error("malloc");
        if (fread(text,1,(size_t)n,f)!=n || !th_valid_utf8(text,(size_t)n))
            rt_panic(1,"expected UTF-8 package data");
        B_LOCAL value=b_s(str_new((const char *)text,(int64_t)n));
        free(text);
        b_push(entries,value);
        left-=n;
    }
    if (fgetc(f)!=EOF || ferror(f) || fclose(f)) rt_panic(1,"image changed while reading");
}
static bool real_folder(const char *path) {
    struct stat st;
    if (mkdir(path,0700) && errno!=EEXIST) return false;
    return !lstat(path,&st) && S_ISDIR(st.st_mode);
}
static int pack_image(B plan) {
    if (!real_folder("target")) return 1;
    char *leaf=host_string(plan,3),dst[PATH_MAX],tmp[]="target/.thorn-pack-XXXXXX";
    add_path(dst,"target",leaf);
    free(leaf);
    struct stat st;
    if (!lstat(dst,&st)) {
        if (!S_ISREG(st.st_mode)) return 1;
    } else if (errno!=ENOENT) return 1;
    int fd=mkstemp(tmp);
    if (fd<0) return 1;
    FILE *f=fdopen(fd,"wb");
    if (!f) { close(fd); unlink(tmp); return 1; }
    int bad=0;
    for (int64_t i=4;i<b_len(plan);++i) {
        Str text=field(plan,i);
        uint64_t n=(uint64_t)str_bytes(text);
        for (int k=7;k>=0;--k) if (fputc((int)(n>>(8*k))&255,f)==EOF) bad=1;
        if (fwrite(str_ptr(text),1,(size_t)n,f)!=n) bad=1;
    }
    if (fclose(f) || bad || rename(tmp,dst)) { unlink(tmp); return 1; }
    char *id=host_string(plan,1),*hash=host_string(plan,2);
    printf("%s %s %s\n",id,hash,dst);
    free(id); free(hash);
    return 0;
}
static void discard_stage(const char *path) {
    DIR *d=opendir(path);
    if (!d) return;
    struct dirent *e;
    while ((e=readdir(d))) {
        if (!strcmp(e->d_name,".") || !strcmp(e->d_name,"..")) continue;
        char child[PATH_MAX];
        struct stat st;
        add_path(child,path,e->d_name);
        if (lstat(child,&st)) continue;
        if (S_ISDIR(st.st_mode)) discard_stage(child); else unlink(child);
    }
    closedir(d);
    rmdir(path);
}
static int install_image(B plan) {
    if (!real_folder("vendor")) return 1;
    char *leaf=host_string(plan,3),dst[PATH_MAX],tmp[]="vendor/.thorn-fetch-XXXXXX";
    add_path(dst,"vendor",leaf);
    free(leaf);
    struct stat st;
    if (!lstat(dst,&st) || errno!=ENOENT || !mkdtemp(tmp)) return 1;
    char path[PATH_MAX],src[PATH_MAX];
    add_path(path,tmp,"thorn.toml");
    add_path(src,tmp,"src");
    if (write_new(path,field(plan,4)) || mkdir(src,0700)) goto fail_install;
    for (int64_t i=5;i<b_len(plan);i+=2) {
        char *name=host_string(plan,i);
        size_t n=strlen(name);
        if (!n || n>128 || strspn(name,"abcdefghijklmnopqrstuvwxyz0123456789._")!=n) {
            free(name); goto fail_install;
        }
        int count=snprintf(path,sizeof path,"%s/%s.th",src,name);
        free(name);
        if (count<0 || (size_t)count>=sizeof path) goto fail_install;
        char *start=path+strlen(src)+1;
        for (size_t j=0;j<n;++j) if (start[j]=='.') {
            start[j]=0;
            if (!real_folder(path)) goto fail_install;
            start[j]='/';
        }
        if (write_new(path,field(plan,i+1))) goto fail_install;
    }
    if (renameat2(AT_FDCWD,tmp,AT_FDCWD,dst,RENAME_NOREPLACE)) goto fail_install;
    printf("installed %s; manifest and lock unchanged\n",dst);
    return 0;
fail_install:
    discard_stage(tmp);
    return 1;
}
/* Browser projects use the same generated program with a separate WASI
 * link. Stage both files first. An existing unowned output isn't a cache:
 * never truncate an existing program or a user's loader. */
static int web_build(B plan) {
    if (!real_folder("target")) return 1;
    char temp[]="target/.thorn-web-XXXXXX",include[PATH_MAX],src[PATH_MAX];
    char wasm[PATH_MAX],loader[PATH_MAX],module[PATH_MAX];
    compiler_directory(include);
    char *target=host_string(plan,2);
    if (!mkdtemp(temp)) host_error("browser scratch");
    add_path(src,temp,"app.c");
    add_path(wasm,temp,"app.wasm");
    add_path(loader,temp,"thorn.mjs");
    add_path(module,include,"thorn.mjs");
    int status=1;
    if (!write_new(src,field(plan,1))) {
        char *cc[]={"zig","cc","-Oz","-target","wasm32-wasi","-ffp-contract=off",
                    "-std=gnu11","-DTHORN_PLAIN_MALLOC=1","-I",include,
                    "-Wl,-z,stack-size=1048576","-Wl,--max-memory=134217728",
                    "-Wl,--strip-all",src,"-o",wasm,NULL};
        if (!call_process(cc)) {
            FILE *in=fopen(module,"rb");
            FILE *out=fopen(loader,"wbx");
            bool ok=in && out;
            if (ok) {
                char buf[8192];
                size_t count;
                while ((count=fread(buf,1,sizeof buf,in))>0) {
                    if (fwrite(buf,1,count,out)!=count) { ok=false; break; }
                }
                ok=ok && !ferror(in);
            }
            if (in && fclose(in)) ok=false;
            if (out && fclose(out)) ok=false;
            if (ok && !link(loader,"target/thorn.mjs")) {
                if (!link(wasm,target)) status=0;
                else unlink("target/thorn.mjs");
            }
        }
    }
    if (status) fprintf(stderr,"could not publish WebAssembly and loader; check Zig and existing outputs\n");
    unlink(loader);
    unlink(wasm);
    unlink(src);
    rmdir(temp);
    free(target);
    return status;
}
static int execute(B plan) {
    char *op=host_string(plan,0);
    int status=0;
    if (!strcmp(op,"pack") || !strcmp(op,"fetch")) {
        status=!strcmp(op,"pack") ? pack_image(plan) : install_image(plan);
        if (status) fprintf(stderr,"source package not published\n");
    } else if (!strcmp(op,"pins") || !strcmp(op,"savepins")) {
        status=publish_lock(plan,!strcmp(op,"savepins"));
        if (status) fprintf(stderr,"could not write package pins\n");
    } else if (!strcmp(op,"differences") || !strcmp(op,"format")) {
        for (int64_t i=1;i<b_len(plan);i+=3) {
            char *path=host_string(plan,i);
            if (!strcmp(op,"differences")) { puts(path); status=1; }
            else if (replace_source(path,field(plan,i+1),field(plan,i+2))) {
                fprintf(stderr,"could not replace changed source %s\n",path);
                status=1;
            }
            free(path);
            if (status && !strcmp(op,"format")) break;
        }
    } else if (!strcmp(op,"new")) {
        char *folder=host_string(plan,1);
        if (mkdir(folder,0700) || chdir(folder)) host_error(folder);
        free(folder);
        if (mkdir("src",0700) || mkdir("tests",0700)) host_error("project");
        for (int64_t i=2;i<b_len(plan);i+=2) {
            char *path=host_string(plan,i);
            if (write_new(path,field(plan,i+1))) host_error(path);
            free(path);
        }
    } else if (!strcmp(op,"print")) {
        Str s=field(plan,1);
        size_t n=(size_t)str_bytes(s);
        if (fwrite(str_ptr(s),1,n,stdout)!=n || putchar('\n')==EOF || fflush(stdout))
            host_error("stdout");
    } else if (!strcmp(op,"test")) {
        int total=0, failed=0;
        Str app=field(plan,1);
        if (str_bytes(app) && invoke(app,NULL,plan,0,false)) { free(op); return 1; }
        for (int64_t i=2;i<b_len(plan);i+=2) {
            char *name=host_string(plan,i);
            int rc=invoke(field(plan,i+1),NULL,plan,0,true);
            ++total;
            failed+=rc!=0;
            printf("%s %s\n",rc?"FAILED":"ok",name);
            free(name);
        }
        if (failed) {
            fprintf(stderr,"%d of %d tests failed\n",failed,total);
            status=1;
        } else printf("%d passed\n",total);
    } else if (!strcmp(op,"emit-file")) {
        char *path=host_string(plan,2);
        if (write_new(path,field(plan,1))) {
            fprintf(stderr,"cannot write %s; pass -o with a fresh output name\n",path);
            status=1;
        }
        free(path);
    } else if (!strcmp(op,"error")) {
        char *message=host_string(plan,1);
        fprintf(stderr,"%s\n",message);
        free(message);
        status=1;
    } else if (!strcmp(op,"web")) {
        status=web_build(plan);
    } else if (!strcmp(op,"build")) {
        char *path=host_string(plan,2);
        status=invoke(field(plan,1),path,plan,0,false);
        free(path);
    } else if (!strcmp(op,"run")) {
        status=invoke(field(plan,1),NULL,plan,b_len(plan)-2,true);
    } else if (strcmp(op,"checked")) rt_panic(1,"unknown host operation");
    free(op);
    return status;
}
/* A checked source error normally terminates the command. Give each query
 * its own address space, not an exception path that could leave half a
 * graph in the next request. Neither the parent nor the child writes a
 * project file, builds or runs the user's program. */
enum { MAX_FRAME = 8<<20 };

static int read_frame(B *message) {
    char header[1024];
    size_t length=0;
    bool present=false;
    for (int i=0;;++i) {
        if (!fgets(header,sizeof header,stdin)) return !i && feof(stdin) ? 0 : -1;
        if (i>32 || !strchr(header,'\n')) return -1;
        if (!strcmp(header,"\r\n") || !strcmp(header,"\n")) break;
        if (!strncasecmp(header,"Content-Length:",15)) {
            if (present) return -1;
            char *end=NULL;
            errno=0;
            unsigned long n=strtoul(header+15,&end,10);
            if (errno || !n || n>MAX_FRAME || !end ||
                (strcmp(end,"\r\n") && strcmp(end,"\n"))) return -1;
            length=(size_t)n;
            present=true;
        }
    }
    if (!present) return -1;
    char *data=malloc(length);
    if (!data) host_error("editor message");
    size_t n=fread(data,1,length,stdin);
    if (n==length) b_move(message,b_s(str_new(data,(int64_t)n)));
    free(data);
    return n==length && b_valid_source(message->s) ? 1 : -1;
}
static int write_frame(Str reply) {
    size_t n=(size_t)str_bytes(reply);
    return printf("Content-Length: %zu\r\n\r\n",n)<0 ||
           fwrite(str_ptr(reply),1,n,stdout)!=n || fflush(stdout);
}
static B query(B plan, B root, bool verify) {
    int channel[2];
    if (pipe(channel) || fflush(stdout)) host_error("editor pipe");
    pid_t pid=fork();
    if (pid<0) host_error("editor process");
    if (!pid) {
        close(channel[0]);
        if (dup2(channel[1],STDOUT_FILENO)<0) _exit(1);
        close(channel[1]);
        B_LOCAL inputs={0};
        if (verify) catalog(&inputs,"");
        for (int round=0;round<=1024;++round) {
            B_LOCAL payload=b_export_editorquery_s_Ls_Ls_s(plan,inputs,root);
            Str body=payload.s;
            size_t n=(size_t)str_bytes(body);
            if (verify && n>5 && !memcmp(str_ptr(body),"scan:",5)) {
                char *dir=strndup(str_ptr(body)+5,n-5);
                if (!dir) _exit(1);
                catalog(&inputs,dir);
                free(dir);
                continue;
            }
            if (fwrite(str_ptr(body),1,n,stdout)!=n || fflush(stdout)) _exit(1);
            _exit(0);
        }
        _exit(1);
    }
    close(channel[1]);
    size_t cap=4096,len=0;
    char *bytes=malloc(cap);
    if (!bytes) host_error("editor response");
    bool received=false;
    while (len<=MAX_FRAME) {
        if (len==cap) {
            cap*=2;
            bytes=realloc(bytes,cap);
            if (!bytes) host_error("editor response");
        }
        ssize_t got=read(channel[0],bytes+len,cap-len);
        if (!got) { received=true; break; }
        if (got>0) len+=(size_t)got;
        else if (errno!=EINTR) break;
    }
    close(channel[0]);
    int status=0;
    while (waitpid(pid,&status,0)<0) if (errno!=EINTR) host_error("editor process");
    B_LOCAL result=b_s(str_new(bytes,received?(int64_t)len:0));
    free(bytes);
    bool ok=received && WIFEXITED(status) && !WEXITSTATUS(status);
    return b_export_report_s_Ls_s_b(plan,result,b_i(ok));
}
static int editor(void) {
    char cwd[PATH_MAX],lib[PATH_MAX];
    if (!getcwd(cwd,sizeof cwd)) host_error("current directory");
    compiler_directory(lib);
    B_LOCAL docs={0};
    B_LOCAL base=b_s(str_new(cwd,(int64_t)strlen(cwd)));
    B_LOCAL root=b_s(str_new(lib,(int64_t)strlen(lib)));
    for (;;) {
        B_LOCAL message={0};
        int rc=read_frame(&message);
        if (rc<=0) return rc<0;
        B_LOCAL plan=b_export_event_Ls_s_Ls_s(message,docs,base);
        char *what=host_string(plan,0);
        bool stop=!strcmp(what,"exit"),send=!strcmp(what,"send");
        bool skip=!strcmp(what,"skip"),verify=!strcmp(what,"verify");
        free(what);
        if (stop) return 0;
        b_move(&docs,b_slice(plan,true,2,false,0));
        if (skip) continue;
        if (send) {
            if (write_frame(field(plan,1))) return 1;
        } else {
            B_LOCAL reply=query(plan,root,verify);
            if (write_frame(reply.s)) return 1;
        }
    }
}

/* Only a project operation changes directory. File commands must retain
   their caller's working directory, even inside a package. */
static void project_root(void) {
    char folder[PATH_MAX],manifest[PATH_MAX];
    if (!getcwd(folder,sizeof folder)) host_error("current directory");
    for (;;) {
        struct stat st;
        add_path(manifest,folder,"thorn.toml");
        if (!lstat(manifest,&st)) {
            if (!S_ISREG(st.st_mode)) rt_panic(1,"expected a regular manifest");
            if (chdir(folder)) host_error(folder);
            return;
        }
        if (errno!=ENOENT || !strcmp(folder,"/")) host_error("thorn.toml");
        char *last=strrchr(folder,'/');
        if (!last) host_error("project root");
        if (last==folder) last[1]=0; else *last=0;
    }
}
static int dispatch(void) {
    if (rt_argc==2 && !strcmp(rt_argv[1],"lsp")) return editor();
    B_LOCAL input=b_args(), entries={0};
    if (b_len(input) && str_bytes(field(input,0))==3 && !memcmp(str_ptr(field(input,0)),"fmt",3)) {
        bool project=true;
        for (int i=2;i<rt_argc;i++) if (rt_argv[i][0]!='-') project=false;
        if (project) { project_root(); sources_under(&entries,"src",0); sources_under(&entries,"tests",0); }
    }
    char path[PATH_MAX];
    compiler_directory(path);
    B_LOCAL root=b_s(str_new(path,(int64_t)strlen(path)));
    /* On the check path the planner may issue a rendered error and
       exit(1). Its successful output (if any) always travels in plan. */
    int saved=-1;
    bool check=rt_argc>1 && !strcmp(rt_argv[1],"check");
    for (int i=2; check && i<rt_argc; ++i) {
        if (!strcmp(rt_argv[i],"--diagnostic-format=json") ||
           (!strcmp(rt_argv[i],"--diagnostic-format") && i+1<rt_argc &&
             !strcmp(rt_argv[i+1],"json"))) check=false;
    }
    if (check) {
        saved=dup(STDOUT_FILENO);
        if (saved<0 || dup2(STDERR_FILENO,STDOUT_FILENO)<0) host_error("diagnostic output");
    }
    B_LOCAL version=b_s(str_new(THORN_VERSION,sizeof(THORN_VERSION)-1));
    B_LOCAL plan={0};
    for (int round=0;;++round) {
        if (round>1024) rt_panic(1,"too many dependency directories");
        b_move(&plan,b_export_route_Ls_Ls_Ls_s_s(input,entries,root,version));
        Str op=field(plan,0);
        if (!round && str_bytes(op)==6 && !memcmp(str_ptr(op),"framed",6)) {
            char *image=host_string(plan,1);
            records(&entries,image);
            free(image);
            continue;
        }
        if (str_bytes(op)!=4 || memcmp(str_ptr(op),"scan",4)) break;
        char *dir=host_string(plan,1);
        if (!*dir) project_root();
        catalog(&entries,dir);
        free(dir);
    }
    if (saved>=0) {
        if (fflush(stdout) || dup2(saved,STDOUT_FILENO)<0) host_error("check output");
        close(saved);
    }
    return execute(plan);
}
int main(int argc, char **argv) {
    rt_init(argc,argv,"engine.th");
    int status=dispatch();
    rt_finish();
    return status;
}
