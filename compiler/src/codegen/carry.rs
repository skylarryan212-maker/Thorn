//! Add digit sequences or multiply by a small factor. Run only a proved prefix;
//! leave the first unproved iteration (including any error) to the normal loop.

use super::{fill, Fx, Gen};
use crate::ast::BinOp;
use crate::tir::*;
use crate::types::TyKind;

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        TExprKind::Local(l) => Some(l),
        _ => None,
    }
}

fn slot(p: &TPlace) -> Option<LocalId> {
    match p.kind {
        TPlaceKind::Local(l) => Some(l),
        _ => None,
    }
}

/// Either a[i] or its zero-extended form. Both mean a[i] for the common prefix.
fn input(e: &TExpr, i: LocalId) -> Option<LocalId> {
    let mut read = e;
    let mut guarded = None;
    if let TExprKind::Cond(test, yes, no) = &e.kind {
        let TExprKind::Binary(BinOp::Lt, idx, len) = &test.kind else {
            return None;
        };
        let TExprKind::Builtin(Builtin::Len, args) = &len.kind else {
            return None;
        };
        if local(idx) != Some(i) || !matches!(no.kind, TExprKind::Int(0)) {
            return None;
        }
        guarded = Some(local(args.first()?)?);
        read = yes;
    }
    let TExprKind::Index(base, idx) = &read.kind else {
        return None;
    };
    let id = local(base)?;
    (local(idx) == Some(i) && guarded.is_none_or(|g| g == id)).then_some(id)
}

/// Both divisions must read the same side-effect-free value. None of the
/// assignments in the loop can change it.
fn same_base(x: &TExpr, y: &TExpr, written: [LocalId; 3]) -> bool {
    match (&x.kind, &y.kind) {
        (TExprKind::Int(a), TExprKind::Int(b)) => a == b,
        (TExprKind::Global(a), TExprKind::Global(b)) => a == b,
        (TExprKind::Local(a), TExprKind::Local(b)) => a == b && !written.contains(a),
        _ => false,
    }
}

impl<'a> Gen<'a> {
    pub(super) fn carry_prefix(
        &mut self,
        fx: &mut Fx<'a>,
        header: &'a TFor,
        body: &'a TBlock,
        cursor: &str,
        hi: &str,
    ) -> Option<()> {
        let [TStmt::Assign(v, sum), store, TStmt::Assign(c, quot)] = body.stmts.as_slice() else {
            return None;
        };
        let TExprKind::Binary(BinOp::FloorDiv, dividend, divisor) = &quot.kind else {
            return None;
        };
        let TExprKind::Binary(BinOp::Add, pair, cin) = &sum.kind else {
            return None;
        };
        let TFor::Range {
            var,
            start,
            step: None,
            ..
        } = header
        else {
            return None;
        };
        let (i, v, c) = (*var, slot(v)?, slot(c)?);
        let written = [i, v, c];
        if !matches!(start.kind, TExprKind::Int(0))
            || body.value.is_some()
            || i == v
            || i == c
            || v == c
            || local(dividend) != Some(v)
            || local(cin) != Some(c)
            || !self.hosted
            || self.c_library
            || self.has_no_alloc
            || self.breakpoint.is_some()
            || fx.versioned
            || !fx.inout.is_empty()
            || !matches!(self.kind(sum.ty), TyKind::Int)
            || !matches!(self.kind(quot.ty), TyKind::Int)
        {
            return None;
        }
        let list = |id: LocalId| {
            let ty = fx.f.locals[id as usize].1;
            let TyKind::List(elem) = self.kind(ty) else {
                return None;
            };
            if !matches!(self.kind(elem), TyKind::Int)
                || fx.narrow.contains(&id)
                || fx.stacks.contains(&id)
                || fx.packed_heaps.contains(&id)
                || fx.int_indices.contains(&id)
                || fx.folds.contains_key(&id)
                || fx.rows.widths.contains_key(&id)
            {
                return None;
            }
            Some(ty)
        };
        let (rem, kernel) = match (&pair.kind, store) {
            (TExprKind::Binary(BinOp::Add, x, y), TStmt::Expr(push)) => {
                let TExprKind::BuiltinMut(Builtin::Push, out, args) = &push.kind else {
                    return None;
                };
                let [rem] = args.as_slice() else { return None };
                let (a, b, r) = (input(x, i)?, input(y, i)?, slot(out)?);
                if r == a || r == b {
                    return None;
                }
                let src = fill(
                    include_str!("carry.c"),
                    &[
                        ("$LK", &self.key(list(a)?)),
                        ("$RK", &self.key(list(b)?)),
                        ("$K", &self.key(list(r)?)),
                        ("$LEFT", &fx.lv(a)),
                        ("$RIGHT", &fx.lv(b)),
                        ("$DEST", &fx.lv(r)),
                    ],
                );
                (rem, src)
            }
            (TExprKind::Binary(BinOp::Mul, x, m), TStmt::Assign(out, rem)) => {
                let TPlaceKind::Index(dst, idx) = &out.kind else {
                    return None;
                };
                let TExprKind::Index(src, index) = &x.kind else {
                    return None;
                };
                let (a, m) = (slot(dst)?, local(m)?);
                if local(src) != Some(a)
                    || local(index) != Some(i)
                    || local(idx) != Some(i)
                    || written.contains(&m)
                {
                    return None;
                }
                let src = fill(
                    include_str!("carry_product.c"),
                    &[
                        ("$K", &self.key(list(a)?)),
                        ("$LIST", &fx.lv(a)),
                        ("$FACTOR", &fx.lv(m)),
                    ],
                );
                (rem, src)
            }
            _ => return None,
        };
        let TExprKind::Binary(BinOp::Mod, value, base) = &rem.kind else {
            return None;
        };
        if local(value) != Some(v)
            || !same_base(base, divisor, written)
            || !matches!(self.kind(base.ty), TyKind::Int)
        {
            return None;
        }
        let radix = self.expr(fx, base).c;
        let src = fill(
            &kernel,
            &[
                ("$RADIX", &radix),
                ("$CARRY", &fx.lv(c)),
                ("$SUM", &fx.lv(v)),
                ("$BINDER", &fx.lv(i)),
                ("$INDEX", cursor),
                ("$END", hi),
            ],
        );
        for line in src.lines() {
            fx.line(line);
        }
        Some(())
    }
}
