//! Batch independent, ordered argmins over binary64 columns. Only the pure
//! scoring part may run ahead. Replay every accumulation through the normal
//! emitter in row order, including checks, copy-on-write and widening.

use super::{fill, Fx, Gen};
use crate::ast::BinOp;
use crate::tir::{LocalId, TBlock, TExpr, TExprKind as E, TFor, TPlace, TPlaceKind as P, TStmt};
use crate::types::{Ty, TyKind, TypeTable};
use std::fmt::Write;

const ENABLE: &str = "#if defined(__linux__) && defined(__x86_64__) && defined(__SSE2__) && (__GNUC__ >= 12 || __clang_major__ >= 16) && defined(__OPTIMIZE__) && !defined(__FAST_MATH__) && !__FINITE_MATH_ONLY__ && __FLT_EVAL_METHOD__ == 0";

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        E::Local(l) => Some(l),
        _ => None,
    }
}

fn slot(p: &TPlace) -> Option<LocalId> {
    match p.kind {
        P::Local(l) => Some(l),
        _ => None,
    }
}

fn range(h: &TFor, first: i128) -> Option<(LocalId, &TExpr)> {
    let TFor::Range {
        var,
        start,
        end,
        step: None,
    } = h
    else {
        return None;
    };
    matches!(start.kind,E::Int(x) if x==first).then_some((*var, end))
}

struct Score<'a> {
    t: &'a TypeTable,
    rows: Vec<(LocalId, LocalId)>,
    columns: Vec<LocalId>,
    nodes: usize,
    reads_row: bool,
}

impl Score<'_> {
    // Return a fully parenthesized expression with one canonical candidate
    // index. Match the seed and recurrence independently; no reassociation.
    fn expr(&mut self, e: &TExpr, index: Option<LocalId>) -> Option<String> {
        self.nodes += 1;
        if self.nodes > 96 || self.t.shallow(e.ty) != Ty::FLOAT {
            return None;
        }
        match &e.kind {
            E::Local(x) if self.rows.iter().any(|(v, _)| x == v) => {
                self.reads_row = true;
                Some(format!("row{x}[b]"))
            }
            E::Index(base, i) => {
                if !match index {
                    Some(j) => local(i) == Some(j),
                    None => matches!(i.kind, E::Int(0)),
                } {
                    return None;
                }
                let c = local(base)?;
                if !self.columns.contains(&c) {
                    self.columns.push(c);
                }
                Some(format!("col{c}[j]"))
            }
            E::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), x, y) => Some(format!(
                "({} {} {})",
                self.expr(x, index)?,
                op.symbol(),
                self.expr(y, index)?
            )),
            _ => None,
        }
    }
}

impl<'a> Gen<'a> {
    pub(super) fn argmin_prefix(
        &mut self,
        fx: &mut Fx<'a>,
        h: &TFor,
        body: &'a TBlock,
        cursor: &str,
        hi: &str,
    ) -> Option<()> {
        if !self.hosted
            || self.c_library
            || self.has_no_alloc
            || self.breakpoint.is_some()
            || fx.versioned
            || fx.unicode_version
            || fx.f.env.is_some()
            || !fx.inout.is_empty()
            || body.value.is_some()
        {
            return None;
        }
        let (i, _) = range(h, 0)?;
        let mut score = Score {
            t: &self.t,
            rows: vec![],
            columns: vec![],
            nodes: 0,
            reads_row: false,
        };
        let mut rest = body.stmts.as_slice();
        while let [TStmt::Assign(p, e), more @ ..] = rest {
            let E::Index(base, at) = &e.kind else { break };
            if score.rows.len() >= 4 || local(at) != Some(i) || self.t.shallow(p.ty) != Ty::FLOAT {
                return None;
            }
            score.rows.push((slot(p)?, local(base)?));
            rest = more;
        }
        let [TStmt::Assign(bp, zero), TStmt::Assign(dp, seed), TStmt::For(scan, inner), tail @ ..] =
            rest
        else {
            return None;
        };
        let (j, end) = range(scan, 1)?;
        let k = local(end)?;
        let [TStmt::Assign(qp, expr), TStmt::If(arms, None)] = inner.stmts.as_slice() else {
            return None;
        };
        let [(cond, yes)] = arms.as_slice() else {
            return None;
        };
        let E::Binary(BinOp::Lt, l, r) = &cond.kind else {
            return None;
        };
        let [TStmt::Assign(winner, idx), TStmt::Assign(minimum, val)] = yes.stmts.as_slice() else {
            return None;
        };
        let (b, d, q) = (slot(bp)?, slot(dp)?, slot(qp)?);
        let mut fixed = vec![i, j, k, b, d, q];
        fixed.extend(score.rows.iter().map(|&(x, _)| x));
        if fixed
            .iter()
            .enumerate()
            .any(|(n, x)| fixed[..n].contains(x))
            || !matches!(zero.kind, E::Int(0))
            || self.t.shallow(bp.ty) != Ty::INT
            || self.t.shallow(dp.ty) != Ty::FLOAT
            || self.t.shallow(qp.ty) != Ty::FLOAT
            || inner.value.is_some()
            || yes.value.is_some()
            || local(l)? != q
            || local(r)? != d
            || slot(winner)? != b
            || local(idx)? != j
            || slot(minimum)? != d
            || local(val)? != q
        {
            return None;
        }
        let cost = score.expr(seed, None)?;
        if cost != score.expr(expr, Some(j))?
            || !score.reads_row
            || !(1..=4).contains(&score.columns.len())
        {
            return None;
        }
        let inputs: Vec<_> = score
            .rows
            .iter()
            .map(|&(_, l)| l)
            .chain(score.columns.iter().copied())
            .collect();
        let list = |l: LocalId| self.kind(fx.f.locals[l as usize].1);
        for &a in &inputs {
            if !matches!(list(a),TyKind::List(el) if self.t.shallow(el)==Ty::FLOAT)
                || fx.folds.contains_key(&a)
            {
                return None;
            }
        }
        // No calls, control flow, updates of the search state, or writes to
        // either collection. Distinct list locals may share storage: replay
        // uses ordinary COW, and we retain no pointers across any write.
        if tail.len() > 8 {
            return None;
        }
        for s in tail {
            let TStmt::Compound(p, BinOp::Add | BinOp::Sub, rhs) = s else {
                return None;
            };
            if !matches!(self.t.shallow(p.ty), Ty::FLOAT | Ty::INT)
                || !matches!(rhs.kind, E::Int(_) | E::Float(_) | E::Local(_))
            {
                return None;
            }
            match &p.kind {
                P::Local(v) if !fixed.contains(v) => {}
                P::Index(dst, at) if local(at) == Some(b) => {
                    let a = slot(dst)?;
                    if inputs.contains(&a) || !matches!(list(a), TyKind::List(_)) {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        let count = fx.lv(k);
        let mut guard = format!("{hi} >= 8 && {count} >= 8");
        let (mut params, mut args, mut loads) = (String::new(), String::new(), String::new());
        for &(x, a) in &score.rows {
            let src = fx.lv(a);
            write!(guard, " && {src} && {src}->len >= {hi}").unwrap();
            write!(params, ", const double *src{x}").unwrap();
            write!(args, ", {src}->data + {cursor}").unwrap();
            writeln!(
                loads,
                "    V row{x}[2]; memcpy(row{x}, src{x}, sizeof row{x});"
            )
            .unwrap();
        }
        for &a in &score.columns {
            let src = fx.lv(a);
            write!(guard, " && {src} && {src}->len >= {count}").unwrap();
            write!(params, ", const double *col{a}").unwrap();
            write!(args, ", {src}->data").unwrap();
        }
        let name = format!("argmin_{}", self.helpers.len());
        self.helpers += &fill(
            include_str!("argmin.c"),
            &[
                ("$ENABLE", ENABLE),
                ("$NAME", &name),
                ("$PARAMS", &params),
                ("$LOAD", &loads),
                ("$COST", &cost),
            ],
        );
        fx.line(ENABLE);
        fx.line(&format!(
            "/* ordered argmin batches */ if ({guard} && __builtin_cpu_supports(\"avx2\")) {{"
        ));
        fx.indent += 1;
        fx.line(&format!("while ({hi} - {cursor} >= 8) {{"));
        fx.indent += 1;
        fx.line("int64_t winners[8]; double scores[8], last[8];");
        fx.line(&format!("{name}({count}{args}, winners, scores, last);"));
        fx.line(&format!("for (int lane=0; lane<8; ++lane, ++{cursor}) {{"));
        fx.indent += 1;
        fx.line(&format!("{} = {cursor};", fx.lv(i)));
        for &(x, a) in &score.rows {
            fx.line(&format!("{} = {}->data[{cursor}];", fx.lv(x), fx.lv(a)));
        }
        fx.line(&format!(
            "{} = winners[lane]; {} = scores[lane];",
            fx.lv(b),
            fx.lv(d)
        ));
        fx.line(&format!(
            "{} = {count} - 1; {} = last[lane];",
            fx.lv(j),
            fx.lv(q)
        ));
        for s in tail {
            self.stmt(fx, s);
        }
        for _ in 0..3 {
            fx.indent -= 1;
            fx.line("}");
        }
        fx.line("#endif");
        Some(())
    }
}
