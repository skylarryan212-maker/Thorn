//! Integer dot products with a backwards, circular index. Replace the
//! per-element wrap with a slice of a doubled, reversed coefficient table.
use super::*;

const ENABLE: &str = "#if defined(__linux__) && defined(__x86_64__) && (__GNUC__ >= 12 || __clang_major__ >= 16) && defined(__OPTIMIZE__) && !defined(THORN_NO_RING_AVX2)";

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        TExprKind::Local(l) => Some(l),
        _ => None,
    }
}

fn cursor(stmt: &TStmt, n: usize) -> Option<LocalId> {
    let TStmt::Assign(place, expr) = stmt else {
        return None;
    };
    let TPlaceKind::Local(p) = place.kind else {
        return None;
    };
    let TExprKind::Cond(test, reset, step) = &expr.kind else {
        return None;
    };
    let TExprKind::Binary(BinOp::Eq, x, zero) = &test.kind else {
        return None;
    };
    let TExprKind::Binary(BinOp::Sub, y, one) = &step.kind else {
        return None;
    };
    (local(x) == Some(p)
        && local(y) == Some(p)
        && matches!(zero.kind, TExprKind::Int(0))
        && matches!(one.kind, TExprKind::Int(1))
        && matches!(reset.kind, TExprKind::Int(k) if k == n as i128-1))
    .then_some(p)
}

fn coefficients(f: &TFn, list: &TExpr) -> Option<Vec<i32>> {
    let id = local(list)?;
    let (place, literal) = f.body.stmts.iter().find_map(|s| match s {
        TStmt::Assign(p, e) if matches!(p.kind, TPlaceKind::Local(l) if l==id) => Some((p, e)),
        _ => None,
    })?;
    let TExprKind::List(items) = &literal.kind else {
        return None;
    };
    if !(8..=64).contains(&items.len())
        || f.params.contains(&id)
        || !split_prefix::closed(f, place, id, &HashSet::from([std::ptr::from_ref(list)]))
    {
        return None;
    }
    let c = items
        .iter()
        .map(|e| match e.kind {
            TExprKind::Int(i) => i32::try_from(i).ok(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    // If every sample fits i32, 2^31 * (2^32 - 1) bounds the
    // absolute value of every product and partial sum in *any* order.
    let norm: u64 = c.iter().map(|x| u64::from(x.unsigned_abs())).sum();
    (norm <= u64::from(u32::MAX)).then_some(c)
}

impl<'a> Gen<'a> {
    pub(super) fn emit_ring(
        &mut self,
        fx: &mut Fx<'a>,
        header: &'a TFor,
        body: &'a TBlock,
    ) -> Option<()> {
        let TFor::List {
            vars: ForVars::One(k),
            list,
        } = header
        else {
            return None;
        };
        let (last, sums) = body.stmts.split_last()?;
        if !matches!(last, TStmt::Assign(..))
            || !(1..=4).contains(&sums.len())
            || body.value.is_some()
            || !fx.inout.is_empty()
            || fx.versioned
            || !self.hosted
            || self.c_library
            || self.breakpoint.is_some()
            || self.has_no_alloc
        {
            return None;
        }
        let coeff = coefficients(fx.f, list)?;
        let n = coeff.len();
        let p = cursor(last, n)?;
        let int = |l: LocalId| self.kind(fx.f.locals[l as usize].1) == TyKind::Int;
        if !int(p) || !int(*k) || p == *k {
            return None;
        }
        let mut changed = vec![p, *k];
        let mut channels = Vec::new();
        for stmt in sums {
            let TStmt::Compound(out, BinOp::Add, product) = stmt else {
                return None;
            };
            let TPlaceKind::Local(sum) = out.kind else {
                return None;
            };
            let TExprKind::Binary(BinOp::Mul, a, b) = &product.kind else {
                return None;
            };
            let sample = if local(b) == Some(*k) {
                a
            } else if local(a) == Some(*k) {
                b
            } else {
                return None;
            };
            let TExprKind::Index(base, index) = &sample.kind else {
                return None;
            };
            let ring = local(base)?;
            let TyKind::List(element) = self.kind(base.ty) else {
                return None;
            };
            if self.kind(element) != TyKind::Int
                || !int(sum)
                || changed.contains(&sum)
                || local(index) != Some(p)
                || fx.narrow.contains(&ring)
                || fx.stacks.contains(&ring)
                || fx.packed_heaps.contains(&ring)
                || fx.folds.contains_key(&ring)
            {
                return None;
            }
            changed.push(sum);
            channels.push((fx.lv(sum), fx.lv(ring), self.key(base.ty)));
        }

        let name = format!("rt_ring_dot_{n}");
        if self.lazy_done.insert(name.clone()) {
            self.helpers += &fill(
                include_str!("ring.c"),
                &[
                    ("$ENABLE", ENABLE),
                    ("$NAME", &name),
                    ("$SIZE", &n.to_string()),
                ],
            );
        }
        let table = coeff
            .iter()
            .rev()
            .cycle()
            .take(n * 2)
            .map(i32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let pos = fx.lv(p);
        let ready = fx.tmp_plain("bool".into());
        let mut guard = format!(
            "__builtin_cpu_supports(\"avx2\") && (uint64_t){pos} < {n} && len_{}({}) == {n}",
            self.key(list.ty),
            fx.lv(local(list)?)
        );
        for (sum, ring, key) in &channels {
            write!(guard, " && !{sum} && len_{key}({ring}) >= {n}").unwrap();
        }
        fx.line(&format!("{ready} = false;"));
        fx.line(ENABLE);
        fx.line(&format!("/* bounded circular dot */ if ({guard}) {{"));
        fx.indent += 1;
        fx.line(&format!("static const int64_t weights[] = {{{table}}};"));
        // Physical slot j uses coefficient (p-j) mod n. After n terms
        // the cursor is unchanged, and the binder retains the final term.
        fx.line(&format!(
            "const int64_t *w = weights + ({} - {pos});",
            n - 1
        ));
        fx.line(&format!("int64_t result[{}];", channels.len()));
        let calls = channels
            .iter()
            .enumerate()
            .map(|(i, (_, ring, _))| format!("{name}({ring}->data, w, &result[{i}])"))
            .collect::<Vec<_>>();
        fx.line(&format!("if ({}) {{", calls.join(" && ")));
        fx.indent += 1;
        for (i, (sum, _, _)) in channels.iter().enumerate() {
            fx.line(&format!("{sum} = result[{i}];"));
        }
        fx.line(&format!(
            "{} = {}; {ready} = true;",
            fx.lv(*k),
            coeff[n - 1]
        ));
        fx.indent -= 1;
        fx.line("}");
        fx.indent -= 1;
        fx.line("}");
        fx.line("#endif");
        fx.line(&format!("if (!{ready}) {{"));
        fx.indent += 1;
        self.for_stmt_stock(fx, header, body);
        fx.indent -= 1;
        fx.line("}");
        Some(())
    }
}
