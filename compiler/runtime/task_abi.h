
/* Internal host interface, enabled only in task projects. No Thorn heap
   pointer escapes a thread. The owner retains the scalar closure context
   and input views until the last worker joins. The map transport carries
   counted bytes: a generated adapter interprets a successful message as
   either UTF-8 or native f32 object bytes. Errors remain UTF-8. */
#define THORN_TASKS 1
typedef ThornResult (*ThornJob)(const void *, ThornView);
ThornResult th_task_copy(bool, ThornView);
ThornResult th_task_invalid_text(void);
ThornResult th_task_map(const ThornView *, int64_t, int64_t, int64_t, int64_t,
                        ThornJob, const void *, ThornResult *);
ThornResult th_task_serve(int64_t, int64_t, int64_t, int64_t, ThornJob, const void *);
ThornResult th_task_stream(int64_t, int64_t, int64_t, int64_t, ThornJob, const void *);
ThornResult th_task_line(void);
ThornResult th_task_stats(void);
bool th_task_cancelled(void);
bool th_task_cancel(void);
bool th_task_drain(void);
int64_t th_task_worker(void);
bool th_task_wait(int64_t);
