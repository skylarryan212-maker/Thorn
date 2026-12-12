//! Bounded integer rows. Separate proofs:
//! (1) all successful writes to each source keep it in a small interval;
//! (2) the checked loop version already establishes bounds and ownership.
//! Only an effect-free point assignment with a provably nontrapping RHS
//! can become a row kernel. The original checked loop remains the fallback.
use super::narrow::repeat_of;
use crate::ast::BinOp;
use crate::tir::*;
use crate::types::{Ty, TyKind, TypeTable};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Span(i128, i128);
type Known = HashMap<LocalId, Span>;
#[derive(Default)]
pub(super) struct Facts(Known);

fn list(ty: Ty, t: &TypeTable) -> bool {
    matches!(t.kind(t.shallow(ty)),TyKind::List(x) if t.shallow(*x)==Ty::INT)
}

// Every endpoint operation combines signed 64-bit inputs; i128 is enough
// even for either product of extrema. Check every intermediate, not just
// the final result. The only opaque producer is a checked positive modulus:
// its dividend may still trap during initialization; it is never rewritten.
fn bounds(e: &TExpr, t: &TypeTable, known: &Known) -> Option<Span> {
    if t.shallow(e.ty) != Ty::INT {
        return None;
    }
    let value = match &e.kind {
        TExprKind::Int(x) => Span(*x, *x),
        TExprKind::Index(a, _) => {
            let TExprKind::Local(l) = a.kind else {
                return None;
            };
            *known.get(&l)?
        }
        TExprKind::Binary(BinOp::Mod, a, b) if t.shallow(a.ty) == Ty::INT => {
            let TExprKind::Int(d @ 1..) = b.kind else {
                return None;
            };
            Span(0, d - 1)
        }
        TExprKind::Binary(op, a, b) => {
            let Span(x, y) = bounds(a, t, known)?;
            let Span(u, v) = bounds(b, t, known)?;
            match op {
                BinOp::Add => Span(x + u, y + v),
                BinOp::Sub => Span(x - v, y - u),
                BinOp::Mul => {
                    let products = [x * u, x * v, y * u, y * v];
                    Span(*products.iter().min()?, *products.iter().max()?)
                }
                BinOp::FloorDiv if u == v && u > 0 => Span(x.div_euclid(u), y.div_euclid(u)),
                _ => return None,
            }
        }
        _ => return None,
    };
    (value.0 >= i64::MIN as i128 && value.1 <= i64::MAX as i128).then_some(value)
}

enum Store<'a> {
    Whole(&'a TExpr),
    Item(&'a TExpr),
}

impl Facts {
    fn infer(f: &TFn, t: &TypeTable) -> Self {
        if f.env.is_some() || f.inout.iter().any(|x| *x) {
            return Self::default();
        }
        let mut places = vec![0_usize; f.locals.len()];
        let mut writes: HashMap<LocalId, Vec<Store<'_>>> = HashMap::new();
        let mut tuples = HashMap::new();
        let mut implicit = false;
        visit_block(&f.body, &mut |node| match node {
            // Range binders are integers. Decline functions with implicit
            // bindings that can instead introduce whole lists or tuples.
            Node::Stmt(TStmt::For(h, _)) => implicit |= !matches!(h, TFor::Range { .. }),
            Node::Stmt(TStmt::Match(..))
            | Node::Expr(TExpr {
                kind: TExprKind::Match(..),
                ..
            }) => implicit = true,
            Node::Place(TPlace {
                kind: TPlaceKind::Local(l),
                ..
            }) => places[*l as usize] += 1,
            Node::Stmt(TStmt::Assign(p, e)) => match &p.kind {
                TPlaceKind::Local(l) if list(p.ty, t) => {
                    writes.entry(*l).or_default().push(Store::Whole(e))
                }
                TPlaceKind::Local(l) => {
                    if let TExprKind::Tuple(items) = &e.kind {
                        tuples.insert(*l, items);
                    }
                }
                TPlaceKind::Index(base, _) if list(base.ty, t) => {
                    if let TPlaceKind::Local(l) = base.kind {
                        writes.entry(l).or_default().push(Store::Item(e));
                    }
                }
                _ => {}
            },
            _ => {}
        });
        if implicit {
            return Self::default();
        }
        // Every mutable use including a reference argument, push or compound
        // store contains a local place. An unclassified one disqualifies the
        // list. All plain reads (including snapshots) keep value semantics.
        writes.retain(|&id,defs| !f.params.contains(&id)
            && places[id as usize]==defs.len()
            && defs.iter().any(|d| matches!(d,Store::Whole(e) if repeat_of(e).is_some() || matches!(e.kind,TExprKind::List(_)))));
        let prove = |range: Span| {
            let mut live: Known = writes.keys().map(|&l| (l, range)).collect();
            // Simultaneous induction: a row may consume yesterday's values
            // from any surviving row. Remove dependencies on excluded rows
            // to a fixed point; never use a partially converged answer.
            for _ in 0..8 {
                let inside = |e: &TExpr| {
                    bounds(e, t, &live).is_some_and(|x| range.0 <= x.0 && x.1 <= range.1)
                };
                let bounded =
                    |e: &TExpr| matches!(e.kind,TExprKind::Local(l) if live.contains_key(&l));
                let valid = |d: &Store<'_>| match d {
                    Store::Item(e) => inside(e),
                    Store::Whole(e) => match &e.kind {
                        TExprKind::List(items) => items.iter().all(inside),
                        TExprKind::Local(_) => bounded(e),
                        TExprKind::TupleGet(v, k) => {
                            let TExprKind::Local(id) = v.kind else {
                                return false;
                            };
                            // Typed parallel assignment saves one hidden
                            // tuple; no other mutable use can replace it.
                            places[id as usize] == 1
                                && !f.params.contains(&id)
                                && f.locals[id as usize].0 == format!("$t{id}")
                                && tuples
                                    .get(&id)
                                    .and_then(|xs| xs.get(*k as usize))
                                    .is_some_and(bounded)
                        }
                        _ => repeat_of(e).is_some_and(|(x, _, _)| inside(x)),
                    },
                };
                let dead: Vec<_> = live
                    .keys()
                    .filter(|l| !writes[*l].iter().all(valid))
                    .copied()
                    .collect();
                if dead.is_empty() {
                    return live;
                }
                for l in dead {
                    live.remove(&l);
                }
            }
            Known::new()
        };
        let mut facts = prove(Span(i32::MIN as i128, i32::MAX as i128));
        facts.extend(prove(Span(0, i32::MAX as i128)));
        Self(facts)
    }
}

pub(super) struct Plan {
    pub dst: LocalId,
    pub src: Vec<LocalId>,
    rhs: String,
}

impl Plan {
    // Reuse only the affine reads the incumbent guarded loop has checked.
    // No loads from the destination, scalar calls or unchecked operators.
    fn render(&mut self, e: &TExpr, var: LocalId, reads: &mut u32) -> Option<String> {
        match &e.kind {
            TExprKind::Int(v) if i32::try_from(*v).is_ok() => Some(format!("((int64_t)({v}))")),
            TExprKind::Index(base, idx) => {
                let TExprKind::Local(l) = base.kind else {
                    return None;
                };
                if l == self.dst {
                    return None;
                }
                let counter = |x: &TExpr| matches!(x.kind,TExprKind::Local(i) if i==var);
                let offset = match &idx.kind {
                    _ if counter(idx) => "i".to_string(),
                    TExprKind::Binary(op @ (BinOp::Add | BinOp::Sub), a, b) if counter(a) => {
                        let TExprKind::Int(k @ 0..=2048) = b.kind else {
                            return None;
                        };
                        format!("i {} INT64_C({k})", op.symbol())
                    }
                    _ => return None,
                };
                let id = if let Some(i) = self.src.iter().position(|&x| x == l) {
                    i
                } else {
                    if self.src.len() >= 4 {
                        return None;
                    }
                    self.src.push(l);
                    self.src.len() - 1
                };
                *reads += 1;
                Some(format!("a{id}[{offset}]"))
            }
            TExprKind::Binary(op @ (BinOp::Add | BinOp::Sub | BinOp::Mul), a, b) => {
                let left = self.render(a, var, reads)?;
                let right = self.render(b, var, reads)?;
                Some(format!("({left} {} {right})", op.symbol()))
            }
            _ => None,
        }
    }

    pub(super) fn helper(&self, name: &str) -> String {
        let args = (0..self.src.len())
            .map(|i| format!(", const int64_t *a{i}"))
            .collect::<String>();
        // The hint only applies to this proven, effect-free helper. GCC
        // can otherwise reject vectorization solely for the scalar tail.
        format!(
            r#"
#if defined(__GNUC__) && !defined(__clang__) && __GNUC__ >= 12
__attribute__((optimize("vect-cost-model=dynamic")))
#endif
static void {name}(int64_t lo, int64_t hi, int64_t *restrict dest{args}) {{
    for (int64_t i = lo; i < hi; ++i) dest[i] = {};
}}
"#,
            self.rhs
        )
    }
}

pub(super) fn plan(
    cache: &mut Option<Facts>,
    f: &TFn,
    t: &TypeTable,
    h: &TFor,
    body: &TBlock,
) -> Option<Plan> {
    let TFor::Range { var, step, .. } = h else {
        return None;
    };
    if body.value.is_some()
        || !matches!(
            step.as_ref().map(|x| &x.kind),
            None | Some(TExprKind::Int(1))
        )
    {
        return None;
    }
    let [TStmt::Assign(p, v)] = body.stmts.as_slice() else {
        return None;
    };
    let TPlaceKind::Index(base, index) = &p.kind else {
        return None;
    };
    let TPlaceKind::Local(dst) = base.kind else {
        return None;
    };
    if !list(base.ty, t) || !matches!(index.kind,TExprKind::Local(l) if l==*var) {
        return None;
    }
    let TExprKind::Binary(BinOp::FloorDiv, num, div) = &v.kind else {
        return None;
    };
    let TExprKind::Int(d @ 1..=2147483647) = div.kind else {
        return None;
    };
    let mut plan = Plan {
        dst,
        src: vec![],
        rhs: String::new(),
    };
    let mut reads = 0;
    let expression = plan.render(num, *var, &mut reads)?;
    if reads < 2 {
        return None;
    }
    let known = &cache.get_or_insert_with(|| Facts::infer(f, t)).0;
    known.get(&dst)?;
    let Span(lo, _) = bounds(num, t, known)?;
    plan.rhs = if lo >= 0 {
        format!("(int64_t)((uint64_t){expression} / UINT64_C({d}))")
    } else {
        // The constant divisor is strictly positive; floor semantics are
        // required for negative numerators. No division trap is possible.
        format!("rt_floordiv({expression}, INT64_C({d}), 0)")
    };
    Some(plan)
}
