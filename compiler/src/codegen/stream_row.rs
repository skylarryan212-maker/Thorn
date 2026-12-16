//! Borrow an entire short decimal record from the active input block.
//! The buffer doesn't advance until every conversion is known to succeed.
use super::*;

impl<'a> Gen<'a> {
    pub(super) fn stream_decimal_row(
        &mut self,
        fx: &mut Fx<'a>,
        source: &'a TExpr,
        row: LocalId,
        body: &'a TBlock,
    ) -> Option<()> {
        if !fx.is_main || self.breakpoint.is_some() || self.c_library || self.word_lists {
            return None;
        }
        let ss = &body.stmts;
        let unpack = self.unpack_plan(fx, ss)?;
        let n = unpack.targets.len();
        if !matches!(unpack.src.kind, TExprKind::Local(l) if l == row)
            || !split_prefix::closed_binder(
                fx.f,
                source,
                row,
                &HashSet::from([std::ptr::from_ref(unpack.src)]),
            )
        {
            return None;
        }

        let stores = self.decimal_stores(fx, ss, &unpack)?;
        let end = 2 + n * 2;
        if self.lazy_done.insert("rt_decimal_row".into()) {
            self.helpers += &fill(
                include_str!("stream_row.c"),
                &[
                    ("$NAME", "rt_decimal_row"),
                    ("$EXTRA", ""),
                    ("$LEFT", "rt_in.hi - rt_in.lo"),
                    ("$START", "rt_in.buf + rt_in.lo"),
                    ("$POS", "rt_in.lo"),
                ],
            );
        }
        let fields = fx.tmp_plain("struct { int64_t v[4]; }".into());
        fx.loops.push(fx.frames.len());
        fx.line(&format!(
            "/* streamed decimal row */ if (rt_decimal_row({fields}.v, {n})) {{"
        ));
        fx.indent += 1;
        self.emit_decimal_stores(fx, &stores, &fields);
        fx.indent -= 1;
        fx.line("} else {");
        fx.indent += 1;
        fx.line(&format!("if (!rt_stdin_next_line(&{})) break;", fx.lv(row)));
        self.stmts(fx, &ss[..end]);
        fx.indent -= 1;
        fx.line("}");
        self.stmts(fx, &ss[end..]);
        fx.loops.pop();
        fx.indent -= 1;
        fx.line("}");
        Some(())
    }

    pub(super) fn decimal_stores(
        &self,
        fx: &Fx<'a>,
        ss: &'a [TStmt],
        unpack: &Unpack<'a>,
    ) -> Option<Vec<&'a TPlace>> {
        // The only reads are immediate int(field) assignments in field order.
        // The field strings cannot be observed on the next
        // iteration, at a loop exit, from a closure, or by a later statement.
        let n = unpack.targets.len();
        if !(2..=4).contains(&n) || unpack.sep.is_some() {
            return None;
        }
        let mut stores = Vec::new();
        for (i, &id) in unpack.targets.iter().enumerate() {
            let TStmt::Assign(binding, _) = &ss[2 + i] else {
                return None;
            };
            let TStmt::Assign(dest, value) = ss.get(2 + n + i)? else {
                return None;
            };
            let (arg, split_prefix::WordUse::Integer) = split_prefix::word_use(&self.t, value)?
            else {
                return None;
            };
            if self.kind(dest.ty) != TyKind::Int
                || !matches!(arg.kind, TExprKind::Local(l) if l == id)
                || !split_prefix::closed(
                    fx.f,
                    binding,
                    id,
                    &HashSet::from([std::ptr::from_ref(arg)]),
                )
            {
                return None;
            }
            match &dest.kind {
                TPlaceKind::Local(_) => {}
                TPlaceKind::Index(base, index)
                    if matches!(base.kind, TPlaceKind::Local(l) if !fx.narrow.contains(&l) && !fx.stacks.contains(&l) && !fx.packed_heaps.contains(&l) && !fx.folds.contains_key(&l))
                        && matches!(self.kind(base.ty), TyKind::List(_))
                        && matches!(index.kind, TExprKind::Local(_) | TExprKind::Int(_)) => {}
                _ => return None,
            }
            stores.push(dest);
        }

        Some(stores)
    }
    pub(super) fn emit_decimal_stores(
        &mut self,
        fx: &mut Fx<'a>,
        stores: &[&'a TPlace],
        fields: &str,
    ) {
        // Keep the ordinary assignment order, copy-on-write and bounds checks.
        for (i, place) in stores.iter().copied().enumerate() {
            fx.frames.push(vec![]);
            let ptr = self.place_ptr(fx, place);
            self.store_at(fx, &ptr, Val::b(format!("{fields}.v[{i}]")), place.ty);
            self.pop_frame(fx);
        }
    }
}
