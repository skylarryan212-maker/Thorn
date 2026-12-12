
/* Appended to host.c only for a program with checked worker operations.
   The caller owns this scope, all inputs and all join handles until close().
   Workers own the messages they remove from the FIFO. */
#include <stdatomic.h>

#ifdef _WIN32
#include <process.h>
typedef HANDLE Thread;
typedef SRWLOCK Lock;
typedef CONDITION_VARIABLE Cond;
#define WORKER unsigned __stdcall
#define DONE 0
static void lock(Lock *m) { AcquireSRWLockExclusive(m); }
static void unlock(Lock *m) { ReleaseSRWLockExclusive(m); }
static void notify(Cond *c) { WakeConditionVariable(c); }
static void broadcast(Cond *c) { WakeAllConditionVariable(c); }
static void wait_for(Cond *c, Lock *m) {
    if (!SleepConditionVariableSRW(c, m, INFINITE, 0)) abort();
}
#else
#include <pthread.h>
typedef pthread_t Thread;
typedef pthread_mutex_t Lock;
typedef pthread_cond_t Cond;
#define WORKER void *
#define DONE NULL
static void lock(Lock *m) { if (pthread_mutex_lock(m)) abort(); }
static void unlock(Lock *m) { if (pthread_mutex_unlock(m)) abort(); }
static void notify(Cond *c) { if (pthread_cond_signal(c)) abort(); }
static void broadcast(Cond *c) { if (pthread_cond_broadcast(c)) abort(); }
static void wait_for(Cond *c, Lock *m) { if (pthread_cond_wait(c, m)) abort(); }
#endif

enum { MAX_WORKERS = 64, MAX_QUEUE = 4096 };
typedef struct {
    int64_t id, deadline;
    Socket socket;
} Item;
typedef struct Group Group;
typedef struct {
    Group *group;
    int64_t number, deadline;
    Thread thread;
} Worker;
typedef enum { FINISHED, EXPIRED, CANCELLED, INVALID, FAILED, OUTCOMES } Outcome;

struct Group {
    Lock mutex;
    Cond ready, space;
    Worker workers[MAX_WORKERS];
    int started;
    Item *queue;
    int cap, head, count, active, peak_active, peak_queue;
    bool closed, server;
    atomic_bool cancel, drain;
    ThornJob run;
    const void *context;
    const ThornView *input;
    ThornResult *output;
    ThornResult cause;
    int64_t outcomes[OUTCOMES];
};
static _Thread_local Worker *current;

ThornResult th_task_copy(bool ok, ThornView view) {
    char *copy = malloc(view.len ? view.len : 1);
    if (!copy) return problem("task could not allocate result");
    if (view.len) memcpy(copy, view.data, view.len);
    return (ThornResult){ok, copy, view.len, dispose_text};
}
static void drop_text(ThornResult r) { if (r.release) r.release(r.data); }
static int64_t after_ms(int64_t ms) {
    int64_t now = th_host_steady_ms();
    if (now < 0 || ms > INT64_MAX - now) return -1;
    return ms ? now + ms : 0;
}
static bool expired(int64_t deadline) {
    if (!deadline) return false;
    int64_t now = th_host_steady_ms();
    return now < 0 || now >= deadline;
}
static bool stopping(Group *g) {
    return atomic_load(&g->cancel);
}
bool th_task_cancelled(void) {
    return current && (stopping(current->group) || expired(current->deadline));
}
bool th_task_cancel(void) {
    if (!current) return false;
    Group *g = current->group;
    lock(&g->mutex);
    atomic_store(&g->cancel, true);
    broadcast(&g->space);
    unlock(&g->mutex);
    return true;
}
bool th_task_drain(void) {
    if (!current || !current->group->server) return false;
    atomic_store(&current->group->drain, true);
    return true;
}
int64_t th_task_worker(void) { return current ? current->number : 0; }
bool th_task_wait(int64_t ms) {
    if (!current || ms < 0 || ms > 86400000) return false;
    int64_t end = after_ms(ms);
    if (end < 0) return false;
    while (!th_task_cancelled()) {
        int64_t now = th_host_steady_ms();
        if (now < 0) return false;
        if (now >= end) return true;
        if (th_host_pause_ms(end - now > 10 ? 10 : end - now)) return false;
    }
    return false;
}

/* On first failure wake a blocked producer, then join before releasing
   any results. Only the winning error transfers to the owner. */
static void fail_map(Group *g, ThornResult why) {
    lock(&g->mutex);
    if (!atomic_exchange(&g->cancel, true)) {
        g->cause = why;
        why.release = NULL;
    }
    broadcast(&g->space);
    unlock(&g->mutex);
    drop_text(why);
}

static Outcome process_map(Group *g, Item item) {
    if (stopping(g)) return CANCELLED;
    if (!expired(item.deadline)) {
        ThornResult result = g->run(g->context, g->input[item.id]);
        if (!expired(item.deadline)) {
            if (!result.ok) {
                fail_map(g, result);
                return FAILED;
            }
            g->output[item.id] = result;
            return FINISHED;
        }
        drop_text(result);
    }
    fail_map(g, problem("task scope deadline expired"));
    return EXPIRED;
}

static WORKER work(void *arg) {
    current = arg;
    Group *g = current->group;
    lock(&g->mutex);
    for (;;) {
        while (!g->count && !g->closed) wait_for(&g->ready, &g->mutex);
        if (!g->count) break;
        Item item = g->queue[g->head];
        g->head = (g->head + 1) % g->cap;
        g->count--;
        if (++g->active > g->peak_active) g->peak_active = g->active;
        notify(&g->space);
        unlock(&g->mutex);

        current->deadline = item.deadline;
        Outcome outcome = process_map(g, item);

        lock(&g->mutex);
        g->outcomes[outcome]++;
        g->active--;
    }
    unlock(&g->mutex);
    current = NULL;
    return DONE;
}

static void finish_group(Group *g) {
    lock(&g->mutex);
    g->closed = true;
    broadcast(&g->ready);
    unlock(&g->mutex);
    for (int i = 0; i < g->started; i++) {
#ifdef _WIN32
        if (WaitForSingleObject(g->workers[i].thread, INFINITE) != WAIT_OBJECT_0) abort();
        CloseHandle(g->workers[i].thread);
#else
        if (pthread_join(g->workers[i].thread, NULL)) abort();
#endif
    }
#ifndef _WIN32
    pthread_cond_destroy(&g->space);
    pthread_cond_destroy(&g->ready);
    pthread_mutex_destroy(&g->mutex);
#endif
    free(g->queue);
}

static const char *start_group(Group *g, int64_t n, int64_t cap, int64_t timeout) {
    if (n < 1 || n > MAX_WORKERS) return "workers must be between 1 and 64";
    if (cap < 1 || cap > MAX_QUEUE) return "queue capacity must be between 1 and 4096";
    if (timeout < 0 || timeout > 86400000) return "timeout must be between 0 and 86400000 ms";
    g->cap = (int)cap;
    g->queue = calloc((size_t)cap, sizeof(Item));
    if (!g->queue) return "task queue allocation failed";
    atomic_init(&g->cancel, false);
    atomic_init(&g->drain, false);
#ifdef _WIN32
    InitializeSRWLock(&g->mutex);
    InitializeConditionVariable(&g->ready);
    InitializeConditionVariable(&g->space);
#else
    if (pthread_mutex_init(&g->mutex, NULL)) goto fail;
    if (pthread_cond_init(&g->ready, NULL)) goto fail_mutex;
    if (pthread_cond_init(&g->space, NULL)) goto fail_ready;
#endif
    for (int i = 0; i < n; i++) {
        Worker *w = &g->workers[i];
        w->group = g;
        w->number = i + 1;
#ifdef _WIN32
        w->thread = (HANDLE)_beginthreadex(NULL, 0, work, w, 0, NULL);
        bool failed = !w->thread;
#else
        bool failed = pthread_create(&w->thread, NULL, work, w) != 0;
#endif
        if (failed) {
            finish_group(g);
            return "cannot start all task workers";
        }
        g->started++;
    }
    return NULL;
#ifndef _WIN32
fail_ready:
    pthread_cond_destroy(&g->ready);
fail_mutex:
    pthread_mutex_destroy(&g->mutex);
fail:
    free(g->queue);
    return "cannot initialize task synchronization";
#endif
}

/* Maps wait for space. A server instead reports overload, without reading
   another request into memory. No worker ever waits for another worker. */
static bool submit(Group *g, Item item) {
    lock(&g->mutex);
    while (!g->server && g->count == g->cap && !stopping(g))
        wait_for(&g->space, &g->mutex);
    bool accept = g->count < g->cap && !stopping(g) && !atomic_load(&g->drain);
    if (accept) {
        g->queue[(g->head + g->count) % g->cap] = item;
        if (++g->count > g->peak_queue) g->peak_queue = g->count;
        notify(&g->ready);
    }
    unlock(&g->mutex);
    return accept;
}

ThornResult th_task_map(const ThornView *in, int64_t n, int64_t workers,
                        int64_t queue, int64_t ms, ThornJob job,
                        const void *ctx, ThornResult *out) {
    Group g = {.run=job, .context=ctx, .input=in, .output=out};
    if (ms < 0 || ms > 86400000) return problem("timeout must be between 0 and 86400000 ms");
    int64_t end = after_ms(ms);
    if (end < 0) return problem("task clock unavailable");
    const char *err = start_group(&g, workers, queue, ms);
    if (err) return problem(err);
    for (int64_t i = 0; i < n; i++) {
        if (!submit(&g, (Item){i, end, BAD})) break;
    }
    finish_group(&g);
    if (!stopping(&g)) return (ThornResult){.ok=true};
    for (int64_t i = 0; i < n; i++) drop_text(out[i]);
    return g.cause.data ? g.cause : problem("task scope cancelled");
}

