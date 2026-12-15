//! A forward integer scan: y[j+1] = min(y[j] + step, x[j+1] + a, x[j] + b).
//! Spread a common nonnegative cost over a min only inside a proved block.
//! Do not delete a term: all three additions must be safe even if dominated.

use super::{fill, Fx, Gen};
use crate::ast::BinOp;
use crate::tir::{Builtin, LocalId, TBlock, TExpr, TExprKind as E, TFor, TPlaceKind as P, TStmt};
use crate::types::{Ty, TyKind, TypeTable};

const ENABLE: &str = "#if defined(__linux__) && defined(__x86_64__) && (__GNUC__ >= 12 || __clang_major__ >= 16) && defined(__OPTIMIZE__) && !defined(THORN_NO_MIN_SCAN)";

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        E::Local(l) => Some(l),
        _ => None,
    }
}

fn successor(e: &TExpr, j: LocalId) -> bool {
    matches!(&e.kind,E::Binary(BinOp::Add,a,b) if local(a)==Some(j) && matches!(b.kind,E::Int(1)))
}

struct Term<'a> {
    row: LocalId,
    index: &'a TExpr,
    cost: Option<&'a TExpr>,
}

// Flatten two binary minima in either order. Allow one weight per leaf,
// whether written on the leaf itself or factored onto a pair of terms.
fn terms<'a>(
    t: &TypeTable,
    e: &'a TExpr,
    cost: Option<&'a TExpr>,
    out: &mut Vec<Term<'a>>,
) -> Option<()> {
    if out.len() >= 3 || t.shallow(e.ty) != Ty::INT {
        return None;
    }
    match &e.kind {
        E::Builtin(Builtin::Min2, xs) if xs.len() == 2 => {
            terms(t, &xs[0], cost, out)?;
            terms(t, &xs[1], cost, out)
        }
        E::Binary(BinOp::Add, x, k) if cost.is_none() && t.shallow(k.ty) == Ty::INT => {
            terms(t, x, Some(k), out)
        }
        E::Index(x, i) => {
            out.push(Term {
                row: local(x)?,
                index: i,
                cost,
            });
            Some(())
        }
        _ => None,
    }
}

fn fixed(cost: Option<&TExpr>) -> Option<u16> {
    match cost.map(|k| &k.kind) {
        None => Some(0),
        Some(E::Int(n)) => u16::try_from(*n).ok(),
        _ => None,
    }
}

struct Weight {
    params: &'static str,
    args: String,
    load: String,
}

impl Weight {
    fn parse(t: &TypeTable, fx: &Fx<'_>, cost: Option<&TExpr>, j: LocalId) -> Option<Self> {
        if let Some(k) = fixed(cost) {
            return Some(Self {
                params: "",
                args: String::new(),
                load: format!("V cost = (V){{0}} + {k};"),
            });
        }
        let E::Cond(test, a, b) = &cost?.kind else {
            return None;
        };
        let E::Binary(op @ (BinOp::Eq | BinOp::Ne), l, r) = &test.kind else {
            return None;
        };
        let (mut eq, mut ne) = (fixed(Some(a))?, fixed(Some(b))?);
        if matches!(op, BinOp::Ne) {
            std::mem::swap(&mut eq, &mut ne);
        }
        // Only two indexed string characters. One moves with this loop;
        // the other index is a different, invariant int local. The guarded
        // version has proved both ranges and ASCII before we emit this.
        let chars = |e: &TExpr| {
            let E::Index(s, k) = &e.kind else { return None };
            let id = local(s)?;
            if !fx.guarded.contains(&id) || t.shallow(s.ty) != Ty::STR {
                return None;
            }
            Some((id, local(k)?))
        };
        let (mut x, mut y) = (chars(l)?, chars(r)?);
        if x.1 == j {
            std::mem::swap(&mut x, &mut y);
        }
        if x.1 == j || y.1 != j {
            return None;
        }
        let (s, i, text) = (fx.lv(x.0), fx.lv(x.1), fx.lv(y.0));
        Some(Self {
            params: ", signed char key, const char *text",
            args: format!(", {s}->data[{i}], {text}->data"),
            load: format!(
                "B bytes; memcpy(&bytes, text+j, sizeof bytes);
        V same = __builtin_convertvector(bytes == key, V);
        V cost = (same & {eq}) | (~same & {ne});"
            ),
        })
    }
}

impl Gen<'_> {
    /// Called only inside the existing proved branch of a guarded list loop.
    pub(super) fn minimum_prefix(
        &mut self,
        fx: &mut Fx<'_>,
        header: &TFor,
        body: &TBlock,
        cursor: &str,
        hi: &str,
    ) -> Option<()> {
        let TFor::Range {
            var, start, step, ..
        } = header
        else {
            return None;
        };
        let [TStmt::Assign(p, rhs)] = body.stmts.as_slice() else {
            return None;
        };
        let P::Index(base, at) = &p.kind else {
            return None;
        };
        let P::Local(dst) = base.kind else {
            return None;
        };
        let j = *var;
        if !matches!(start.kind, E::Int(0))
            || step.as_ref().is_some_and(|s| !matches!(s.kind, E::Int(1)))
            || !successor(at, j)
            || body.value.is_some()
            || !self.hosted
            || self.c_library
            || self.has_no_alloc
            || self.breakpoint.is_some()
            || fx.unicode_version
            || fx.f.env.is_some()
            || !fx.inout.is_empty()
        {
            return None;
        }
        let mut taps = vec![];
        terms(&self.t, rhs, None, &mut taps)?;
        let left = taps
            .iter()
            .find(|x| x.row == dst && local(x.index) == Some(j))?;
        let first = taps
            .iter()
            .find(|x| x.row != dst && local(x.index) == Some(j))?;
        let second = taps
            .iter()
            .find(|x| x.row == first.row && successor(x.index, j))?;
        for id in [dst, first.row] {
            if !matches!(self.kind(fx.f.locals[id as usize].1),TyKind::List(el) if self.t.shallow(el)==Ty::INT)
                || !fx.guarded.contains(&id)
                || fx.narrow.contains(&id)
                || fx.stacks.contains(&id)
                || fx.packed_heaps.contains(&id)
                || fx.int_indices.contains(&id)
                || fx.folds.contains_key(&id)
                || fx.rows.widths.contains_key(&id)
            {
                return None;
            }
        }
        let step = fixed(left.cost)?;
        let above = fixed(second.cost)?;
        let weight = Weight::parse(&self.t, fx, first.cost, j)?;
        let (src, dst) = (fx.lv(first.row), fx.lv(dst));
        let name = format!("min_scan_{}", self.helpers.len());
        self.helpers += &fill(
            include_str!("min_scan.c"),
            &[
                ("$ENABLE", ENABLE),
                ("$NAME", &name),
                ("$STEP", &step.to_string()),
                ("$ABOVE", &above.to_string()),
                ("$PARAMS", weight.params),
                ("$LOAD", &weight.load),
            ],
        );
        fx.line(ENABLE);
        fx.line(&format!("/* checked minimum prefix */ if ({hi} >= 24 && {src} != {dst} && __builtin_cpu_supports(\"avx2\")) {{"));
        fx.indent += 1;
        fx.line(&format!(
            "{cursor} = {name}({dst}->data, {src}->data, {hi}{});",
            weight.args
        ));
        fx.line(&format!("if ({cursor}) {} = {cursor} - 1;", fx.lv(j)));
        fx.indent -= 1;
        fx.line("}");
        fx.line("#endif");
        Some(())
    }
}
