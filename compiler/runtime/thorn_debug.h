/* Only linked by thorn debug. The program is single-threaded and may not
   consume stdin. A frame lives on its actual C function's stack; GNU cleanup
   unwinds it on every normal return, including propagated errors. */
typedef struct ThornFrame {
    struct ThornFrame *caller;
    const char *name;
    int line;
} ThornFrame;
static ThornFrame *td_top;
static bool td_hit, td_step;

static void td_leave(ThornFrame *f) { td_top = f->caller; }

static void td_where(void) {
    int depth = 0;
    for (ThornFrame *f = td_top; f; f = f->caller) {
        fprintf(stderr, "  #%d %s at ", depth++, f->name);
        if (f->line) rt_where(f->line); else fputs("<entry>", stderr);
        fputc('\n', stderr);
    }
}

static void td_finish(void) {
    if (!td_hit) fputs("thorn debug: breakpoint not reached\n", stderr);
}

static void td_point(ThornFrame *f, int line, bool selected, const char *text) {
    f->line = line;
    if (!td_step && (!selected || td_hit)) return;
    rt_flush();
    fprintf(stderr, "%s at ", td_hit ? "step" : "breakpoint");
    rt_where(line);
    fprintf(stderr, " in %s\n  %s\n", f->name, text);
    td_hit = true;
    char cmd[64];
    for (;;) {
        fputs("debug [where, step, continue, quit]> ", stderr);
        fflush(stderr);
        if (!fgets(cmd, sizeof cmd, stdin)) {
            fputs("end of debugger input; stopped\n", stderr);
            exit(130);
        }
        cmd[strcspn(cmd, "\r\n")] = 0;
        if (!strcmp(cmd, "where")) td_where();
        else if (!strcmp(cmd, "step")) { td_step = true; return; }
        else if (!strcmp(cmd, "continue")) { td_step = false; return; }
        else if (!strcmp(cmd, "quit")) exit(130);
        else fputs("unknown debugger command\n", stderr);
    }
}
