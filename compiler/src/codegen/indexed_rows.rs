//! Counted sequential reads from a private list of input lines. Keep the
//! original bytes (stdin is still eager), a small header and one scratch
//! row. No loop variable or index is assumed to be dead at loop exit.
use super::*;

struct Bucket {
    table: LocalId,
    row: Ty,
    key: usize,
    value: usize,
}

impl<'a> Gen<'a> {
    pub(super) fn indexed_decimal_rows(
        &mut self,
        fx: &mut Fx<'a>,
        ss: &'a [TStmt],
    ) -> Option<usize> {
        if !self.hosted
            || self.c_library
            || self.has_no_alloc
            || !self.stdin_once
            || self.breakpoint.is_some()
            || self.word_lists
        {
            return None;
        }
        let TStmt::Assign(place, rhs) = ss.first()? else {
            return None;
        };
        let TPlaceKind::Local(list) = place.kind else {
            return None;
        };
        let TExprKind::Builtin(Builtin::Lines, args) = &rhs.kind else {
            return None;
        };
        let [src] = args.as_slice() else {
            return None;
        };
        if !is_stdin(src) {
            return None;
        }
        let at = ss.iter().position(|s| matches!(s, TStmt::For(..)))?;
        let TStmt::For(
            TFor::Range {
                var,
                start,
                end,
                step: None,
            },
            body,
        ) = &ss[at]
        else {
            return None;
        };
        let TExprKind::Int(skip @ 0..=8) = start.kind else {
            return None;
        };
        let unpack = self.unpack_plan(fx, &body.stmts)?;
        let TExprKind::Index(base, idx) = &unpack.src.kind else {
            return None;
        };
        if !matches!(base.kind,TExprKind::Local(id) if id==list)
            || !matches!(idx.kind,TExprKind::Local(id) if id==*var)
            || body.value.is_some()
        {
            return None;
        }
        // Only this one dynamic index at the very start of the loop, and
        // constant prefix reads. Reject aliases, captures and all writes.
        let mut reads = HashSet::from([std::ptr::from_ref(base.as_ref())]);
        visit_block(&fx.f.body, &mut |node| {
            if let Node::Expr(TExpr {
                kind: TExprKind::Index(b, i),
                ..
            }) = node
            {
                if matches!(b.kind,TExprKind::Local(id) if id==list)
                    && matches!(i.kind,TExprKind::Int(k) if 0<=k && k<skip)
                {
                    reads.insert(std::ptr::from_ref(b.as_ref()));
                }
            }
        });
        if !split_prefix::closed(fx.f, place, list, &reads) {
            return None;
        }
        let stores = self.decimal_stores(fx, &body.stmts, &unpack)?;
        let n = stores.len();
        let rest = &body.stmts[2 + 2 * n..];

        if self.lazy_done.insert("rt_indexed_decimal".into()) {
            self.helpers += &fill(
                include_str!("stream_row.c"),
                &[
                    ("$NAME", "rt_indexed_decimal"),
                    ("$EXTRA", ", Str s, int64_t *pos"),
                    ("$LEFT", "str_bytes(s) - *pos"),
                    ("$START", "s->data + *pos"),
                    ("$POS", "*pos"),
                ],
            );
        }
        fx.frames.push(vec![]);
        let input = self.held_expr(fx, src).c;
        let pos = fx.tmp_plain("int64_t".into());
        let k = self.key(place.ty);
        let list = fx.lv(list);
        fx.line(&format!("/* indexed decimal rows */ {pos} = 0;"));
        if skip > 0 {
            fx.line(&format!("{{ Str line; while (len_{k}({list}) < {skip} && str_next_line({input}, &{pos}, &line)) push_{k}(&{list}, line); }}"));
        }
        self.stmts(fx, &ss[1..at]);
        let bound = self.expr(fx, end);
        let hi = fx.tmp_plain("int64_t".into());
        let i = fx.tmp_plain("int64_t".into());
        let v = fx.lv(*var);
        let fields = fx.tmp_plain("struct { int64_t v[4]; }".into());
        let row = fx.tmp("Str".into(), Ty::STR, true);
        fx.line(&format!("{i} = {skip}; {hi} = {};", bound.c));
        if let Some(buckets) = self.buckets(fx, *var, &stores, rest) {
            fx.line(&format!(
                "{{ int64_t limit = {hi}, offset = {pos}, first = {i}; Str input = {input};"
            ));
            fx.indent += 1;
            self.emit_buckets(fx, &buckets, &stores, &v);
            fx.line(&format!("{i} = first; {pos} = offset;"));
            fx.indent -= 1;
            fx.line("}");
        }

        // 0 <= i < hi <= INT64_MAX proves the increment. Continue and
        // break use the ordinary enclosing loop frame.
        fx.line(&format!("for (; {i} < {hi}; ++{i}) {{"));
        fx.indent += 1;
        fx.line(&format!("{v} = {i};"));
        fx.line(&format!(
            "if (rt_indexed_decimal({fields}.v,{n},{input},&{pos})) {{"
        ));
        fx.indent += 1;
        self.emit_decimal_stores(fx, &stores, &fields);
        fx.indent -= 1;
        fx.line("} else {");
        fx.indent += 1;
        // A missing header row can make the true length less than the
        // starting index. Otherwise we have consumed exactly i lines.
        let line = self.line(unpack.src.span);
        fx.line(&format!("if (!rt_line_into({input}, &{pos}, &{row})) rt_index({i}, {i} == {skip} ? len_{k}({list}) : {i}, {line});"));
        self.split_unpack(fx, &body.stmts, Some(&row))
            .expect("proved unpack");
        self.stmts(fx, &body.stmts[2 + n..2 + 2 * n]);
        fx.indent -= 1;
        fx.line("}");
        fx.loops.push(fx.frames.len());
        self.stmts(fx, rest);
        fx.loops.pop();
        fx.indent -= 1;
        fx.line("}");
        self.pop_frame(fx);
        Some(at + 1)
    }

    // Optional second proof: the loop does nothing but append one field
    // to buckets indexed by another field. Outputs must be distinct local
    // lists of int lists. Never batch a call or an observable intermediate.
    fn buckets(
        &self,
        fx: &Fx<'a>,
        var: LocalId,
        stores: &[&TPlace],
        rest: &[TStmt],
    ) -> Option<Vec<Bucket>> {
        if !(1..=4).contains(&rest.len()) {
            return None;
        }
        let mut columns = HashMap::new();
        for (i, place) in stores.iter().enumerate() {
            let TPlaceKind::Local(id) = place.kind else {
                return None;
            };
            if id == var || columns.insert(id, i).is_some() {
                return None;
            }
        }
        let mut tables = HashSet::new();
        rest.iter()
            .map(|st| {
                let TStmt::Expr(TExpr {
                    kind: TExprKind::BuiltinMut(Builtin::Push, place, args),
                    ..
                }) = st
                else {
                    return None;
                };
                let TPlaceKind::Index(base, index) = &place.kind else {
                    return None;
                };
                let TPlaceKind::Local(table) = base.kind else {
                    return None;
                };
                let TExprKind::Local(key) = index.kind else {
                    return None;
                };
                let [TExpr {
                    kind: TExprKind::Local(value),
                    ..
                }] = args.as_slice()
                else {
                    return None;
                };
                if !tables.insert(table)
                    || fx.inout.contains(&table)
                    || !matches!(self.kind(base.ty), TyKind::List(_))
                    || !matches!(self.kind(place.ty),TyKind::List(t) if self.kind(t)==TyKind::Int)
                {
                    return None;
                }
                Some(Bucket {
                    table,
                    row: place.ty,
                    key: *columns.get(&key)?,
                    value: *columns.get(value)?,
                })
            })
            .collect()
    }

    fn emit_buckets(&self, fx: &mut Fx<'a>, buckets: &[Bucket], stores: &[&TPlace], var: &str) {
        let n = stores.len();
        let mut guard = format!("limit >= first + 1024 && limit <= first + 1048576 && limit - first <= (str_bytes(input) - offset) / {}",2*n);
        let mut valid = String::new();
        for b in buckets {
            let t = fx.lv(b.table);
            guard +=
                &format!(" && {t} && {t}->rc == 1 && {t}->len > 0 && {t}->len <= limit - first");
            valid += &format!(" && (uint64_t)fields[{}] < (uint64_t){t}->len", b.key);
        }
        fx.line(&format!("/* reserve private buckets */ if ({guard}) {{"));
        fx.indent += 1;
        fx.line("bool empty = true;");
        for b in buckets {
            let t = fx.lv(b.table);
            fx.line(&format!(
                "for (int64_t j=0; j<{t}->len; ++j) if ({t}->data[j]) {{ empty=false; break; }}"
            ));
        }
        fx.line("if (empty) {");
        fx.indent += 1;
        // Up to 2^20 rows: all counts fit u32. The short decimal grammar
        // guarantees |field| < 10^7. Index casts only follow range checks.
        fx.line(&format!(
            "int32_t (*rows)[{n}] = rt_alloc(rt_array_bytes(0, limit-first, sizeof *rows));"
        ));
        for (j, b) in buckets.iter().enumerate() {
            let t = fx.lv(b.table);
            fx.line(&format!(
                "uint32_t *counts{j} = rt_calloc({t}->len, sizeof(uint32_t));"
            ));
        }
        fx.line("int64_t used=0, next=offset, fields[4];");
        fx.line(&format!(
            "while (used < limit-first && rt_indexed_decimal(fields,{n},input,&next){valid}) {{"
        ));
        fx.indent += 1;
        fx.line(&format!(
            "for (int j=0; j<{n}; ++j) rows[used][j]=(int32_t)fields[j];"
        ));
        for (j, b) in buckets.iter().enumerate() {
            fx.line(&format!("++counts{j}[fields[{}]];", b.key));
        }
        // Commit the cursor only after all accesses are proven to succeed.
        fx.line("++used; offset=next;");
        fx.indent -= 1;
        fx.line("}");
        for (j, b) in buckets.iter().enumerate() {
            let t = fx.lv(b.table);
            let k = self.key(b.row);
            fx.line(&format!("for (int64_t j=0; j<{t}->len; ++j) if (counts{j}[j]) {t}->data[j]=alloc_{k}(counts{j}[j]);"));
            fx.line(&format!("rt_free(counts{j});"));
        }
        fx.line("for (int64_t j=0; j<used; ++j) {");
        fx.indent += 1;
        for (j, b) in buckets.iter().enumerate() {
            let t = fx.lv(b.table);
            let ty = self.cty(b.row);
            // Each row starts empty with exactly as many slots as there
            // are writes. Replay those writes in original order.
            fx.line(&format!(
                "{ty} dest{j}={t}->data[rows[j][{}]]; dest{j}->data[dest{j}->len++]=rows[j][{}];",
                b.key, b.value
            ));
        }
        fx.indent -= 1;
        fx.line("}");
        fx.line("if (used) {");
        fx.indent += 1;
        fx.line(&format!("first+=used; {var}=first-1;"));
        for (j, place) in stores.iter().enumerate() {
            let TPlaceKind::Local(id) = place.kind else {
                unreachable!()
            };
            fx.line(&format!("{}=rows[used-1][{j}];", fx.lv(id)));
        }
        fx.indent -= 1;
        fx.line("}");
        fx.line("rt_free(rows);");
        fx.indent -= 1;
        fx.line("}");
        fx.indent -= 1;
        fx.line("}");
    }
}
