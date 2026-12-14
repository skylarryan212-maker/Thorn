//! The generated adapter creates a worker-owned string or numeric buffer
//! from each message. Only result bytes, not a Thorn heap object, come back.
use super::*;

impl<'a> Gen<'a> {
    pub(super) fn task_call(
        &mut self,
        fx: &mut Fx<'a>,
        op: TaskOp,
        args: &[TExpr],
        a: &[String],
        ty: Ty,
    ) -> Val {
        self.tasks = true;
        let numeric = matches!(op, TaskOp::MapF32(_));
        let id = match op {
            TaskOp::Map(id) | TaskOp::MapF32(id) | TaskOp::Serve(id) | TaskOp::Stream(id) => id,
            TaskOp::Line | TaskOp::Stats => {
                let result = fx.tmp(self.cty(ty), ty, true);
                let call = if op == TaskOp::Line {
                    "th_task_line"
                } else {
                    "th_task_stats"
                };
                fx.line(&format!(
                    "{{ ThornResult reply = {call}();
                    Str text = th_copy_result(&reply);
                    {result}.ok = reply.ok;
                    if (reply.ok) {result}.u.v = text; else {result}.u.e = text; }}"
                ));
                return Val {
                    c: result,
                    owned: true,
                };
            }
            _ => {
                let call = match op {
                    TaskOp::Cancelled => "th_task_cancelled()".into(),
                    TaskOp::Cancel => "th_task_cancel()".into(),
                    TaskOp::Drain => "th_task_drain()".into(),
                    TaskOp::Worker => "th_task_worker()".into(),
                    TaskOp::Wait => format!("th_task_wait({})", a[0]),
                    _ => unreachable!(),
                };
                return self.new_owned(fx, ty, &call);
            }
        };
        let job = self.task_adapter(id, args[4].ty, numeric);
        let result = fx.tmp(self.cty(ty), ty, true);
        let env = self.cty(args[4].ty);
        let context = &a[4];
        let params = format!("{}, {}, {}, {job}, &context", a[1], a[2], a[3]);
        fx.line("rt_flush();");
        fx.line(&format!("{{ {env} context = {context};"));
        let first = &a[0];
        if matches!(op, TaskOp::Serve(_) | TaskOp::Stream(_)) {
            let call = if matches!(op, TaskOp::Stream(_)) {
                "th_task_stream"
            } else {
                "th_task_serve"
            };
            fx.line(&format!("ThornResult reply = {call}({first}, {params});"));
            fx.line(&format!(
                "Str text = th_copy_result(&reply);
                {result}.ok = reply.ok;
                if (reply.ok) {result}.u.v = text; else {result}.u.e = text;"
            ));
        } else if numeric {
            let outer = self.key(args[0].ty);
            let TyKind::List(inner_ty) = self.kind(args[0].ty) else {
                unreachable!()
            };
            let inner = self.key(inner_ty);
            fx.line(&format!(
                "int64_t n = len_{outer}({first});
                ThornView *inbox = n ? rt_calloc((size_t)n, sizeof *inbox) : NULL;
                ThornResult *outbox = n ? rt_calloc((size_t)n, sizeof *outbox) : NULL;
                for (int64_t j = 0; j < n; ++j) {{
                    {inner} item = ({first})->data[j];
                    inbox[j] = (ThornView){{item ? (const char *)item->data : NULL,
                        (size_t)len_{inner}(item) * sizeof(float)}};
                }}
                ThornResult reply = th_task_map(inbox, n, {params}, outbox);
                {result}.ok = reply.ok;
                if (!reply.ok) {{
                    {result}.u.e = th_copy_result(&reply);
                }} else {{
                    {result}.u.v = n ? alloc_{outer}(n) : NULL;
                    for (int64_t j = 0; j < n; ++j) {{
                        ThornResult value = outbox[j];
                        int64_t count = (int64_t)(value.len / sizeof(float));
                        {inner} item = count ? alloc_{inner}(count) : NULL;
                        if (count) {{
                            memcpy(item->data, value.data, value.len);
                            item->len = count;
                        }}
                        if (value.release) value.release(value.data);
                        {result}.u.v->data[j] = item;
                        {result}.u.v->len++;
                    }}
                }}
                rt_free(outbox);
                rt_free(inbox);"
            ));
        } else {
            let key = self.key(args[0].ty);
            fx.line(&format!(
                "int64_t n = len_{key}({first});
                ThornView *inbox = n ? rt_calloc((size_t)n, sizeof *inbox) : NULL;
                ThornResult *outbox = n ? rt_calloc((size_t)n, sizeof *outbox) : NULL;
                for (int64_t j = 0; j < n; ++j) {{
                    Str item = ({first})->data[j];
                    inbox[j] = (ThornView){{str_ptr(item), (size_t)str_bytes(item)}};
                }}
                ThornResult reply = th_task_map(inbox, n, {params}, outbox);
                {result}.ok = reply.ok;
                if (!reply.ok) {{
                    {result}.u.e = th_copy_result(&reply);
                }} else {{
                    {result}.u.v = n ? alloc_{key}(n) : NULL;
                    for (int64_t j = 0; j < n; ++j) {{
                        {result}.u.v->data[j] = th_copy_result(&outbox[j]);
                        {result}.u.v->len++;
                    }}
                }}
                rt_free(outbox);
                rt_free(inbox);"
            ));
        }
        fx.line("}");
        Val {
            c: result,
            owned: true,
        }
    }

    fn task_adapter(&mut self, id: FnId, env: Ty, numeric: bool) -> String {
        let tag = format!("worker_{}_{}", id, self.fnvals.len());
        let f = &self.fns[id as usize];
        let ctx = if f.env.is_some() {
            let c = self.cty(env);
            format!("{c} local = *(const {c} *)context;")
        } else {
            "(void)context;".into()
        };
        let call = self.call_code(id, &Val::b("local"), &["message".into()]);
        if numeric {
            let key = self.key(f.locals[f.params[0] as usize].1);
            let ret = self.cty(f.ret);
            let release = if self.consumed[id as usize][0] {
                String::new()
            } else {
                format!("release_{key}(message);")
            };
            let get = if matches!(self.kind(f.ret), TyKind::Result(..)) {
                format!(
                    "ThornResult copy;
                    if (result.ok) {{
                        {key} values = result.u.v;
                        copy = th_task_copy(true, (ThornView){{values ? (const char *)values->data : NULL,
                            (size_t)len_{key}(values) * sizeof(float)}});
                        release_{key}(values);
                    }} else {{
                        Str error = result.u.e;
                        copy = th_task_copy(false, (ThornView){{str_ptr(error), (size_t)str_bytes(error)}});
                        release_str(error);
                    }}"
                )
            } else {
                format!(
                    "ThornResult copy = th_task_copy(true, (ThornView){{result ? (const char *)result->data : NULL,
                        (size_t)len_{key}(result) * sizeof(float)}});
                    release_{key}(result);"
                )
            };
            // Only the generated owner supplies this view. Each row's
            // allocation bounds already fit the list heap representation.
            writeln!(
                self.fnvals,
                "static ThornResult {tag}(const void *context, ThornView input) {{
                {ctx}
                int64_t count = (int64_t)(input.len / sizeof(float));
                {key} message = count ? alloc_{key}(count) : NULL;
                if (count) {{
                    memcpy(message->data, input.data, input.len);
                    message->len = count;
                }}
                {ret} result = {call};
                {release}
                {get}
#ifdef THORN_DEBUG_ALLOC
                if (rt_live != rt_forever) rt_debug_fail(\"numeric worker allocation leaked\");
#endif
                return copy;
            }}"
            )
            .unwrap();
            return tag;
        }
        let release = if self.consumed[id as usize][0] {
            ""
        } else {
            "release_str(message);"
        };
        let get = if matches!(self.kind(f.ret), TyKind::Result(..)) {
            "bool ok = result.ok; Str text = ok ? result.u.v : result.u.e;"
        } else {
            "bool ok = true; Str text = result;"
        };
        let ret = self.cty(f.ret);
        writeln!(self.fnvals, "static ThornResult {tag}(const void *context, ThornView input) {{
            {ctx}
            bool ascii;
            if (!th_scan_utf8((const unsigned char *)input.data, input.len, &ascii))
                return th_task_invalid_text();
            Str message = str_new(input.data, (int64_t)input.len);
            if (message) message->ascii = ascii;
            {ret} result = {call};
            {release}
            {get}
            ThornResult copy = th_task_copy(ok, (ThornView){{str_ptr(text), (size_t)str_bytes(text)}});
            release_str(text);
#ifdef THORN_DEBUG_ALLOC
            if (rt_live != rt_forever) rt_debug_fail(\"worker allocation leaked\");
#endif
            return copy;
        }}").unwrap();
        tag
    }
}
