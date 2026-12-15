//! Batch the arithmetic of small all-pairs reductions over an exclusively owned list.
//! This runs *inside* an existing guarded list loop. Only the per-pair, independent,
//! binary64 expressions can run in parallel. Every field update still happens in its
//! original order; never reassociate a reduction or use an approximate reciprocal.
//!
//! A step has the form i in 0..N, j in i+1..N, followed optionally by a pointwise
//! sweep. The pair expressions may read only fields of i and j that no pair writes,
//! plus locals already defined in this pair. The only possible failure is a single
//! source-level division. Check every denominator for either signed zero before any
//! divide. A fault has the same line and reason, and no partial writes are observable:
//! no callback, escape, shared state, allocation, or other failure can occur here.

use super::{c_float, guarded::Proof, Fx, Gen};
use crate::ast::BinOp;
use crate::tir::*;
use crate::types::{Ty, TyKind, TypeTable};
use std::fmt::Write;

const ENABLE: &str = "#if defined(__linux__) && defined(__x86_64__) && defined(__GNUC__) && __GNUC__ >= 12 && !defined(__clang__) && defined(__OPTIMIZE__) && !defined(__FAST_MATH__) && __FLT_EVAL_METHOD__ == 0";

fn unit_range(h: &TFor) -> Option<(LocalId, &TExpr, &TExpr)> {
    let TFor::Range {
        var,
        start,
        end,
        step,
    } = h
    else {
        return None;
    };
    step.as_ref()
        .is_none_or(|s| matches!(s.kind, TExprKind::Int(1)))
        .then_some((*var, start, end))
}

fn fixed(s: &TStmt) -> Option<(LocalId, &TExpr, usize, &TBlock)> {
    let TStmt::For(h, b) = s else {
        return None;
    };
    let (v, lo, hi) = unit_range(h)?;
    let TExprKind::Int(n @ 3..=6) = hi.kind else {
        return None;
    };
    b.value.is_none().then_some((v, lo, n as usize, b))
}

// Each column of the input index pairs is one allowed subscript. A one-lane
// context is the scalar, pointwise sweep, not a padded vector.
struct Group<'a> {
    t: &'a TypeTable,
    list: LocalId,
    vars: [LocalId; 2],
    lanes: &'a [[usize; 2]],
    group: usize,
    /// Assigned exactly once so far within the current pair, and whether >= 0 or NaN.
    locals: Vec<(LocalId, bool)>,
    reads: Vec<u32>,
}

impl Group<'_> {
    fn column(&self, e: &TExpr) -> Option<usize> {
        let TExprKind::Local(x) = e.kind else {
            return None;
        };
        self.vars.iter().position(|&v| v == x)
    }

    fn dest(&self, p: &TPlace) -> Option<(usize, u32)> {
        let TPlaceKind::Field(base, f) = &p.kind else {
            return None;
        };
        let TPlaceKind::Index(l, idx) = &base.kind else {
            return None;
        };
        (matches!(l.kind,TPlaceKind::Local(x) if x==self.list) && self.t.shallow(p.ty) == Ty::FLOAT)
            .then_some((self.column(idx)?, *f))
    }

    fn pack(&self, f: impl Fn([usize; 2]) -> String) -> String {
        let width = self.lanes.len();
        if width == 1 {
            return f(self.lanes[0]);
        }
        let vals = self
            .lanes
            .iter()
            .copied()
            .map(f)
            .collect::<Vec<_>>()
            .join(",");
        format!("(V{width}){{{vals}}}")
    }

    fn var(&self, id: LocalId) -> String {
        format!("l{}_{id}", self.group)
    }

    fn expr(&mut self, e: &TExpr) -> Option<(String, bool)> {
        if self.t.shallow(e.ty) != Ty::FLOAT {
            return None;
        }
        match &e.kind {
            TExprKind::Float(x) if x.is_finite() => Some((self.pack(|_| c_float(*x)), *x >= 0.0)),
            TExprKind::Field(b, f) => {
                let TExprKind::Index(l, i) = &b.kind else {
                    return None;
                };
                if !matches!(l.kind,TExprKind::Local(x) if x==self.list) {
                    return None;
                }
                let col = self.column(i)?;
                self.reads.push(*f);
                Some((self.pack(|p| format!("r[{}].f{f}", p[col])), false))
            }
            TExprKind::Local(id) => {
                let &(_, nn) = self.locals.iter().find(|(l, _)| l == id)?;
                Some((self.var(*id), nn))
            }
            TExprKind::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), a, b) => {
                let (x, xn) = self.expr(a)?;
                let (y, yn) = self.expr(b)?;
                let square = matches!((op,&a.kind,&b.kind),(BinOp::Mul,TExprKind::Local(l),TExprKind::Local(r)) if l==r);
                Some((
                    format!("({x} {} {y})", op.symbol()),
                    square || (*op != BinOp::Sub && xn && yn),
                ))
            }
            TExprKind::Builtin(Builtin::Sqrt, args) if self.lanes.len() > 1 => {
                let [a] = args.as_slice() else {
                    return None;
                };
                let (x, true) = self.expr(a)? else {
                    return None;
                };
                let suffix = if self.lanes.len() == 4 { "256" } else { "" };
                Some((format!("__builtin_ia32_sqrtpd{suffix}({x})"), true))
            }
            _ => None,
        }
    }
}

struct Kernel {
    before: String,
    checks: Vec<String>,
    after: String,
    updates: String,
    last: Vec<(LocalId, String)>,
}

impl Kernel {
    fn group(
        &mut self,
        g: &mut Group<'_>,
        block: &TBlock,
        count: usize,
    ) -> Option<crate::diag::Span> {
        let (width, group) = (g.lanes.len(), g.group);
        let mut div = None;
        let mut outputs = vec![];
        for s in &block.stmts {
            match s {
                TStmt::Assign(p, e) if g.t.shallow(p.ty) == Ty::FLOAT => {
                    let TPlaceKind::Local(id) = p.kind else {
                        return None;
                    };
                    if g.locals.iter().any(|&(x, _)| x == id) {
                        return None;
                    }
                    let (x, nn) = if let TExprKind::Binary(BinOp::Div, a, b) = &e.kind {
                        if div.is_some() || g.t.shallow(e.ty) != Ty::FLOAT {
                            return None;
                        }
                        div = Some(e.span);
                        let (a, _) = g.expr(a)?;
                        let (b, _) = g.expr(b)?;
                        let den = format!("den{group}");
                        writeln!(self.before, "        V{width} {den} = {b};").unwrap();
                        let suffix = if width == 4 { "256" } else { "" };
                        self.checks.push(format!(
                            "__builtin_ia32_movmskpd{suffix}((V{width})({den} == (V{width}){{0}}))"
                        ));
                        (format!("({a} / {den})"), false)
                    } else {
                        g.expr(e)?
                    };
                    let dst = if div.is_some() {
                        &mut self.after
                    } else {
                        &mut self.before
                    };
                    writeln!(dst, "        V{width} {} = {x};", g.var(id)).unwrap();
                    g.locals.push((id, nn));
                }
                TStmt::Compound(p, op @ (BinOp::Add | BinOp::Sub), e) => {
                    let (col, field) = g.dest(p)?;
                    let (x, _) = g.expr(e)?;
                    let v = format!("delta{group}_{}", outputs.len());
                    writeln!(self.after, "        V{width} {v} = {x};").unwrap();
                    outputs.push((col, field, op.symbol(), v));
                }
                _ => return None,
            }
        }
        if outputs.is_empty()
            || outputs
                .iter()
                .any(|(_, field, _, _)| g.reads.contains(field))
        {
            return None;
        }
        for (lane, pair) in g.lanes[..count].iter().enumerate() {
            for (col, field, op, v) in &outputs {
                writeln!(
                    self.updates,
                    "        r[{}].f{field} {op}= {v}[{lane}];",
                    pair[*col]
                )
                .unwrap();
            }
        }
        self.last = g
            .locals
            .iter()
            .map(|&(id, _)| (id, format!("{}[{}]", g.var(id), count - 1)))
            .collect();
        div
    }
}

impl Gen<'_> {
    /// Emit a CPU-dispatched alternative, leaving the existing scalar loop as the else arm.
    pub(super) fn pairwise(
        &mut self,
        fx: &mut Fx<'_>,
        proof: &Proof,
        h: &TFor,
        body: &TBlock,
        hi: &str,
    ) -> Option<()> {
        if !self.hosted
            || self.c_library
            || self.has_no_alloc
            || self.breakpoint.is_some()
            || !proof.carried.is_empty()
            || fx.f.env.is_some()
            || !fx.inout.is_empty()
        {
            return None;
        }
        let [target] = proof.targets.as_slice() else {
            return None;
        };
        let list = target.local;
        let ty = fx.f.locals[list as usize].1;
        let TyKind::List(elem) = self.kind(ty) else {
            return None;
        };
        let TyKind::Record(id) = self.kind(elem) else {
            return None;
        };
        let fields = &self.t.records[id as usize].fields;
        if !target.written
            || fields.len() > 16
            || fields.iter().any(|(_, t)| self.t.shallow(*t) != Ty::FLOAT)
        {
            return None;
        }
        let (outer, start, end) = unit_range(h)?;
        if !matches!(start.kind, TExprKind::Int(0)) || matches!(end.kind, TExprKind::Int(_)) {
            return None;
        }
        let [pairs, rest @ ..] = body.stmts.as_slice() else {
            return None;
        };
        let (i, lo, n, inside) = fixed(pairs)?;
        let [inner] = inside.stmts.as_slice() else {
            return None;
        };
        let (j, first, m, b) = fixed(inner)?;
        let TExprKind::Binary(BinOp::Add, left, right) = &first.kind else {
            return None;
        };
        if n != m
            || !matches!(lo.kind, TExprKind::Int(0))
            || !matches!(left.kind,TExprKind::Local(x) if x==i)
            || !matches!(right.kind, TExprKind::Int(1))
            || b.stmts.len() > 24
        {
            return None;
        }
        let mut counters = vec![i, j];
        let mut step = Kernel {
            before: String::new(),
            checks: vec![],
            after: String::new(),
            updates: String::new(),
            last: vec![],
        };
        let pairs: Vec<_> = (0..n)
            .flat_map(|a| (a + 1..n).map(move |b| [a, b]))
            .collect();
        let mut line = None;
        for (group, chunk) in pairs.chunks(4).enumerate() {
            // On an odd tail duplicate a real lane; never manufacture an extra
            // address, divide by a placeholder or commit the duplicate's result.
            let mut lanes = chunk.to_vec();
            if lanes.len() % 2 != 0 {
                lanes.push(*chunk.last()?);
            }
            let mut g = Group {
                t: &self.t,
                list,
                vars: [i, j],
                lanes: &lanes,
                group,
                locals: vec![],
                reads: vec![],
            };
            line = Some(self.line(step.group(&mut g, b, chunk.len())?));
        }
        if let [s] = rest {
            let (k, start, l, sweep) = fixed(s)?;
            if n != l || !matches!(start.kind, TExprKind::Int(0)) || sweep.stmts.len() > 12 {
                return None;
            }
            if !counters.contains(&k) {
                counters.push(k);
            }
            for a in 0..n {
                let mut g = Group {
                    t: &self.t,
                    list,
                    vars: [k, k],
                    lanes: &[[a, a]],
                    group: 0,
                    locals: vec![],
                    reads: vec![],
                };
                for stmt in &sweep.stmts {
                    let TStmt::Compound(p, op @ (BinOp::Add | BinOp::Sub), e) = stmt else {
                        return None;
                    };
                    let (_, field) = g.dest(p)?;
                    let (x, _) = g.expr(e)?;
                    writeln!(
                        step.updates,
                        "        r[{a}].f{field} {}= {x};",
                        op.symbol()
                    )
                    .unwrap();
                }
            }
        } else if !rest.is_empty() {
            return None;
        }
        let mut params = String::new();
        let mut args = String::new();
        let mut last = String::new();
        for (id, x) in step.last {
            write!(params, ", double *restrict out{id}").unwrap();
            write!(args, ", &{}", fx.lv(id)).unwrap();
            writeln!(last, "            *out{id} = {x};").unwrap();
        }
        let name = format!("pairwise_{}", self.helpers.len());
        let rec = self.cty(elem);
        let list_ty = self.cty(ty);
        let test = step.checks.join(" | ");
        let line = line?;
        let helper = format!(
            r#"
{ENABLE}
__attribute__((target("avx")))
static void {name}({list_ty} list, int64_t end{params}) {{
    typedef double V2 __attribute__((vector_size(16)));
    typedef double V4 __attribute__((vector_size(32)));
    {rec} r[{n}];
    memcpy(r, list->data, sizeof r);
    for (int64_t s=0; s<end; ++s) {{
{}        if (RT_UNLIKELY(({test}) != 0)) rt_panic({line}, "division by zero");
{}{}        if (s == end - 1) {{
{last}        }}
    }}
    memcpy(list->data, r, sizeof r);
}}
#endif
"#,
            step.before, step.after, step.updates
        );
        if helper.len() > 32768 {
            return None;
        }
        self.helpers += &helper;
        let l = fx.lv(list);
        fx.line(ENABLE);
        fx.line("/* checked pairwise reduction */");
        fx.line(&format!(
            "if ({hi} > 0 && {l}->len >= {n} && __builtin_cpu_supports(\"avx\")) {{"
        ));
        fx.indent += 1;
        fx.line(&format!("{name}({l}, {hi}{args});"));
        fx.line(&format!("{} = {hi} - 1;", fx.lv(outer)));
        for c in counters {
            fx.line(&format!("{} = {};", fx.lv(c), n - 1));
        }
        fx.indent -= 1;
        fx.line("} else");
        fx.line("#endif");
        Some(())
    }
}
