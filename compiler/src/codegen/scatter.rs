//! Compact small batches of first writes into an append-only worklist.
//!
//! For each candidate i, test i>=0 && marks[i]<0, optionally filtered by
//! an ASCII byte, then set marks[i]=marks[source]+k and append i. Nothing
//! is assumed about how candidates were computed (order, duplicates,
//! range, etc.). The ordinary loop remains the slow path.

use super::{byte_literal, Fx};
use crate::ast::BinOp;
use crate::tir::{Builtin, LocalId, TBlock, TExpr, TExprKind as E, TPlaceKind as P, TStmt};
use crate::types::{Ty, TypeTable};

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        E::Local(id) => Some(id),
        _ => None,
    }
}

fn index(e: &TExpr) -> Option<(LocalId, LocalId)> {
    let E::Index(base, i) = &e.kind else {
        return None;
    };
    Some((local(base)?, local(i)?))
}

pub(super) struct Batch {
    marks: LocalId,
    queue: LocalId,
    source: LocalId,
    step: i32,
    filter: Option<(LocalId, BinOp, String)>,
}

pub(super) fn prove(
    t: &TypeTable,
    fx: &Fx<'_>,
    i: LocalId,
    n: usize,
    body: &TBlock,
) -> Option<Batch> {
    if !(2..=8).contains(&n)
        || body.value.is_some()
        || !fx.inout.is_empty()
        || fx.versioned
        || fx.unicode_version
    {
        return None;
    }
    let [TStmt::If(arms, None)] = body.stmts.as_slice() else {
        return None;
    };
    let [(test, yes)] = arms.as_slice() else {
        return None;
    };
    let E::And(left, right) = &test.kind else {
        return None;
    };
    let (nonnegative, vacant, filter) = if let E::And(first, second) = &left.kind {
        let E::Binary(op @ (BinOp::Eq | BinOp::Ne), at, byte) = &right.kind else {
            return None;
        };
        let (s, j) = index(at)?;
        // Lists and maps can also yield a one-byte string. Only index a
        // real local string directly, never a character proxy.
        if j != i || t.shallow(fx.f.locals[s as usize].1) != Ty::STR || fx.char_locals.contains(&s)
        {
            return None;
        }
        (first, second, Some((s, *op, byte_literal(byte)?)))
    } else {
        (left, right, None)
    };
    let (E::Binary(BinOp::Ge, candidate, zero), E::Binary(BinOp::Lt, read, threshold)) =
        (&nonnegative.kind, &vacant.kind)
    else {
        return None;
    };
    let (marks, key) = index(read)?;
    if key != i
        || local(candidate)? != i
        || !matches!(zero.kind, E::Int(0))
        || !matches!(threshold.kind, E::Int(0))
        || yes.value.is_some()
    {
        return None;
    }
    let [TStmt::Assign(dst, value), TStmt::Expr(push)] = yes.stmts.as_slice() else {
        return None;
    };
    let P::Index(base, j) = &dst.kind else {
        return None;
    };
    let E::Binary(BinOp::Add, read, addend) = &value.kind else {
        return None;
    };
    let E::Int(k) = addend.kind else {
        return None;
    };
    let (origin, source) = index(read)?;
    let E::BuiltinMut(Builtin::Push, out, args) = &push.kind else {
        return None;
    };
    let (P::Local(queue), [item]) = (&out.kind, args.as_slice()) else {
        return None;
    };
    // Both arrays must be independent, private, ordinary RtNarrow storage.
    if !matches!(base.kind, P::Local(x) if x==marks)
        || local(j)? != i
        || local(item)? != i
        || origin != marks
        || source == i
        || k < 0
        || *queue == marks
        || ![marks, *queue]
            .iter()
            .all(|id| fx.narrow.contains(id) && !fx.rows.widths.contains_key(id))
    {
        return None;
    }
    Some(Batch {
        marks,
        queue: *queue,
        source,
        step: i32::try_from(k).ok()?,
        filter,
    })
}

impl Batch {
    /// Called only after the whole candidate array has been evaluated once,
    /// in source order. Capacity covers even an all-hit batch, so no pointer
    /// can be invalidated by a grow. Never publish speculative queue slots.
    pub(super) fn emit(&self, fx: &mut Fx<'_>, var: &str, arr: &str, n: usize) {
        let (m, q, s, k) = (
            fx.lv(self.marks),
            fx.lv(self.queue),
            fx.lv(self.source),
            self.step,
        );
        // A negative int32_t converts above INT32_MAX. This single test proves
        // the source occupied and the sum representable before adding.
        let mut guard = format!(
            "!{m}.wide && !{q}.wide && {q}.cap - {q}.len >= {n} \
             && {m}.len <= INT32_MAX && (uint64_t){s} < (uint64_t){m}.len \
             && (uint32_t)((int32_t *){m}.data)[{s}] <= (uint32_t)(INT32_MAX - {k})"
        );
        let mut filter = String::new();
        if let Some((id, op, byte)) = &self.filter {
            let g = fx.lv(*id);
            guard += &format!(" && {g} && {g}->ascii == 1 && {g}->len >= {m}.len");
            filter = format!(" & ({g}->data[pos] {} {byte})", op.symbol());
        }
        for j in 0..n {
            guard += &format!(" && {arr}[{j}] < {m}.len");
        }
        fx.line(&format!(
            "/* checked filtered scatter */ if (RT_LIKELY({guard})) {{"
        ));
        fx.indent += 1;
        fx.line(&format!("int32_t *marks = {m}.data, *items = {q}.data;"));
        fx.line(&format!(
            "int32_t value = marks[{s}] + {k}; int64_t end = {q}.len;"
        ));
        // The source is in range, occupied, and cannot itself be assigned.
        // Map excluded negative indices there as a safe no-op. Test and
        // write sequentially: a duplicate sees the immediately prior write.
        for j in 0..n {
            fx.line(&format!(
                "{{ int32_t pos = {arr}[{j}] < 0 ? {s} : {arr}[{j}];"
            ));
            fx.line(&format!(
                "  int32_t old = marks[pos]; int take = (old < 0){filter};"
            ));
            fx.line("  marks[pos] = take ? value : old; items[end] = pos; end += take; }");
        }
        fx.line(&format!("{q}.len = end; {var} = {arr}[{}];", n - 1));
        fx.indent -= 1;
        fx.line("} else {");
    }
}
