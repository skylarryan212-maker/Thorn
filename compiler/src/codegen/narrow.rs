//! Narrow tables: a local `[int]` list made by `[c]*n` and then only indexed is stored as 32-bit
//! values until a value does not fit, when it widens to 64-bit (`RtNarrow` in the runtime). A
//! table of a million counts then takes 4 MB instead of 8.
//!
//! The representation is invisible only if nothing but the owning function's indexing can reach
//! the list, so the proof accepts two small languages. Either assign only repeated `[c]*n`
//! lists, with optional fixed zero-block appends, or seed with `[c]` and grow with `push(v)`.
//! Both accept length, index reads, writes and checked index updates. A third
//! shape uses the same proof: an empty list with push and pop, stored as a
//! private full-width stack. Other uses (a call, loop over it, copy, capture,
//! `&l`, other method or recovery of an index) require an ordinary list.

use super::contains_mutation;
use crate::ast::BinOp;
use crate::tir::*;
use crate::types::{Ty, TyKind, TypeTable};
use std::collections::{HashMap, HashSet};

/// `[c]*n` or `n*[c]`: the element, the count, and whether the element comes first in the
/// source (operands are evaluated in source order).
pub(super) fn repeat_of(e: &TExpr) -> Option<(&TExpr, &TExpr, bool)> {
    let TExprKind::Binary(BinOp::Mul, a, b) = &e.kind else {
        return None;
    };
    let single = |x: &'_ TExpr| match &x.kind {
        TExprKind::List(items) if items.len() == 1 => Some(()),
        _ => None,
    };
    match (&a.kind, &b.kind) {
        (TExprKind::List(items), _) if single(a).is_some() => Some((&items[0], b, true)),
        (_, TExprKind::List(items)) if single(b).is_some() => Some((&items[0], a, false)),
        _ => None,
    }
}

/// A known, side-effect-free zero block: no implicit temporary list, no
/// arbitrary RHS mutation, and no change in the order of evaluations.
pub(super) fn zero_block(e: &TExpr) -> Option<i128> {
    let (v, count, _) = repeat_of(e)?;
    match (&v.kind, &count.kind) {
        (TExprKind::Int(0), TExprKind::Int(n @ 1..=1024)) => Some(*n),
        _ => None,
    }
}

/// Non-growing tables made with constant counts up to this stay ordinary lists.
const SMALL: i128 = 4096;

#[derive(Default)]
pub(super) struct PrivateLists {
    pub(super) narrow: HashSet<LocalId>,
    pub(super) stacks: HashSet<LocalId>,
}

/// The locals of `f` with purely local storage.
pub(super) fn private_lists(f: &TFn, t: &TypeTable) -> PrivateLists {
    let is_int_list = |l: usize| {
        let ty = f.locals[l].1;
        match t.kind(t.shallow(ty)) {
            TyKind::List(e) => matches!(t.kind(t.shallow(*e)), TyKind::Int),
            _ => false,
        }
    };
    let candidates: HashSet<LocalId> = (0..f.locals.len())
        .filter(|&l| is_int_list(l) && !f.params.contains(&(l as LocalId)))
        .map(|l| l as LocalId)
        .collect();
    if candidates.is_empty() {
        return PrivateLists::default();
    }
    let local_of = |p: &TPlace| match p.kind {
        TPlaceKind::Local(l) if candidates.contains(&l) => Some(l),
        _ => None,
    };
    let local_expr = |e: &TExpr| match e.kind {
        TExprKind::Local(l) if candidates.contains(&l) => Some(l),
        _ => None,
    };
    let mut emptied = HashSet::new();
    let mut popped = HashSet::new();
    let mut recovery = false;
    let mut seeded = HashSet::new();
    let mut pushed = HashSet::new();
    let mut made = HashSet::new();
    let mut large = HashSet::new();
    let mut bad = HashSet::new();
    // Mentions of each candidate, and how many of them are in an accepted form.
    let mut mentions: HashMap<LocalId, (usize, usize)> = HashMap::new();
    let accept = |l: LocalId, n: usize, m: &mut HashMap<LocalId, (usize, usize)>| {
        m.entry(l).or_default().1 += n;
    };
    visit_block(&f.body, &mut |n| match n {
        Node::Stmt(s) => match s {
            TStmt::Assign(p, v) => {
                if let Some(l) = local_of(p) {
                    if let Some((_, count, _)) = repeat_of(v) {
                        // A table made only at small constant sizes saves no memory worth a
                        // check per access.
                        if !matches!(count.kind, TExprKind::Int(k) if k <= SMALL) {
                            large.insert(l);
                        }
                        made.insert(l);
                        accept(l, 1, &mut mentions);
                    } else if matches!(&v.kind, TExprKind::List(items) if items.len() == 1 && !contains_mutation(&items[0]))
                    {
                        seeded.insert(l);
                        accept(l, 1, &mut mentions);
                    } else if matches!(&v.kind, TExprKind::List(items) if items.is_empty()) {
                        emptied.insert(l);
                        accept(l, 1, &mut mentions);
                    }
                } else if let TPlaceKind::Index(base, i) = &p.kind {
                    if let Some(l) = local_of(base) {
                        if contains_mutation(i) || contains_mutation(v) {
                            bad.insert(l);
                        }
                        accept(l, 1, &mut mentions);
                    }
                }
            }
            TStmt::Compound(p, op, v) => {
                if let Some(l) = local_of(p) {
                    if *op == BinOp::Add && zero_block(v).is_some() {
                        large.insert(l);
                        accept(l, 1, &mut mentions);
                    }
                } else if let TPlaceKind::Index(base, i) = &p.kind {
                    if let Some(l) = local_of(base) {
                        let checked = matches!(
                            op,
                            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::FloorDiv | BinOp::Mod
                        );
                        if !checked || contains_mutation(i) || contains_mutation(v) {
                            bad.insert(l);
                        }
                        accept(l, 1, &mut mentions);
                    }
                }
            }
            // Locals bound other than by assignment.
            TStmt::For(h, _) => {
                let mut bind = |l: &LocalId| {
                    bad.insert(*l);
                };
                let vars = |v: &ForVars| match v {
                    ForVars::One(l) => vec![*l],
                    ForVars::Tuple(ls) => ls.clone(),
                };
                match h {
                    TFor::Range { var, .. } | TFor::Str { var, .. } => bind(var),
                    TFor::List { vars: v, .. } => vars(v).iter().for_each(bind),
                    TFor::Enumerate { index, vars: v, .. } => {
                        bind(index);
                        vars(v).iter().for_each(bind)
                    }
                    TFor::Keys { var, .. } | TFor::Set { var, .. } => bind(var),
                    TFor::Items { key, value, .. } => {
                        bind(key);
                        bind(value)
                    }
                }
            }
            TStmt::Match(_, arms) => arms.iter().for_each(|a| bound_by(&a.pat, &mut bad)),
            _ => {}
        },
        Node::Place(p) => {
            if let Some(l) = local_of(p) {
                mentions.entry(l).or_default().0 += 1;
            }
        }
        Node::Expr(e) => match &e.kind {
            TExprKind::Local(l) if candidates.contains(l) => {
                mentions.entry(*l).or_default().0 += 1;
            }
            TExprKind::Index(base, i) => {
                if let Some(l) = local_expr(base) {
                    if contains_mutation(i) {
                        bad.insert(l);
                    }
                    accept(l, 1, &mut mentions);
                }
            }
            TExprKind::BuiltinMut(Builtin::Push, p, args)
                if args.len() == 1 && !contains_mutation(&args[0]) =>
            {
                if let Some(l) = local_of(p) {
                    pushed.insert(l);
                    accept(l, 1, &mut mentions);
                }
            }
            TExprKind::BuiltinMut(Builtin::Pop, p, args) if args.is_empty() => {
                if let Some(l) = local_of(p) {
                    popped.insert(l);
                    accept(l, 1, &mut mentions);
                }
            }
            TExprKind::Builtin(Builtin::Len, a) if a.len() == 1 => {
                if let Some(l) = local_expr(&a[0]) {
                    accept(l, 1, &mut mentions);
                }
            }
            TExprKind::Match(_, arms) => arms.iter().for_each(|a| bound_by(&a.pat, &mut bad)),
            // `l[i]??d` and `l[i]?` turn a bad index into an error value: keep the list.
            TExprKind::Recover(x) => {
                recovery = true;
                if let TExprKind::Index(base, _) = &x.kind {
                    if let Some(l) = local_expr(base) {
                        bad.insert(l);
                    }
                }
            }
            _ => {}
        },
    });
    let mut result = PrivateLists::default();
    for l in &candidates {
        if bad.contains(l) || mentions.get(l).is_none_or(|&(all, ok)| all != ok) {
            continue;
        }
        if emptied.contains(l) || popped.contains(l) {
            if !recovery
                && emptied.contains(l)
                && pushed.contains(l)
                && popped.contains(l)
                && !made.contains(l)
                && !seeded.contains(l)
                && !large.contains(l)
            {
                result.stacks.insert(*l);
            }
            continue;
        }
        let table =
            made.contains(l) && large.contains(l) && !seeded.contains(l) && !pushed.contains(l);
        let queue =
            seeded.contains(l) && pushed.contains(l) && !made.contains(l) && !large.contains(l);
        if table || queue {
            result.narrow.insert(*l);
        }
    }
    result
}

pub(super) fn bound_by(p: &TPat, out: &mut HashSet<LocalId>) {
    match p {
        TPat::Bind(l) => {
            out.insert(*l);
        }
        TPat::Variant(_, ps) | TPat::Tuple(ps) | TPat::List(ps) | TPat::Or(ps) => {
            ps.iter().for_each(|p| bound_by(p, out))
        }
        TPat::Ok(p) | TPat::Err(p) => bound_by(p, out),
        TPat::Wild | TPat::Int(_) | TPat::Str(_) | TPat::Bool(_) => {}
    }
}

/// Hints are only a way to avoid division on an affine access. They do not
/// change evaluation of the index, or authorize a single unchecked read.
#[derive(Default)]
pub(super) struct Rows {
    pub(super) widths: HashMap<LocalId, i128>,
    assigned: HashMap<LocalId, (LocalId, i128)>,
}
fn row_term(e: &TExpr) -> Option<(LocalId, i128)> {
    match &e.kind {
        TExprKind::Binary(BinOp::Add | BinOp::Sub, a, _) => row_term(a),
        TExprKind::Binary(BinOp::Mul, a, b) => match (&a.kind, &b.kind) {
            (TExprKind::Local(l), TExprKind::Int(n)) => Some((*l, *n)),
            _ => None,
        },
        _ => None,
    }
}
impl Rows {
    pub(super) fn hint(&self, index: &TExpr, stride: i128) -> Option<LocalId> {
        let (row, w) = match index.kind {
            TExprKind::Local(i) => self.assigned.get(&i).copied(),
            _ => row_term(index),
        }?;
        (w == stride).then_some(row)
    }
}

/// Refine only existing private narrow tables. Require the same literal
/// zero row at every initializer and append, plus a strided read. Indexed
/// compound updates remain on the ordinary checked representation.
pub(super) fn row_tables(f: &TFn, narrow: &HashSet<LocalId>, t: &TypeTable) -> Rows {
    let mut chosen = Rows::default();
    if narrow.is_empty() {
        return chosen;
    }
    let mut widths = HashMap::new();
    let mut reads = Vec::new();
    let mut appended = HashSet::new();
    let mut bad = HashSet::new();
    visit_block(&f.body, &mut |n| match n {
        Node::Stmt(st @ (TStmt::Assign(p, v) | TStmt::Compound(p, _, v))) => {
            if let TPlaceKind::Local(l) = p.kind {
                // A row used when computing a temporary subscript may be
                // stale by the time of the read. Only ordinary integer locals
                // are safe to inspect; the C helper validates every guess.
                if matches!(st, TStmt::Assign(..)) && t.shallow(v.ty) == Ty::INT {
                    if let Some((row, w)) = row_term(v) {
                        if !f.params.contains(&row)
                            && t.shallow(f.locals[row as usize].1) == Ty::INT
                        {
                            chosen.assigned.insert(l, (row, w));
                        }
                    }
                }
                if narrow.contains(&l) {
                    if let Some(w @ 16..=1024) = zero_block(v) {
                        if widths.insert(l, w).is_some_and(|old| old != w) {
                            bad.insert(l);
                        }
                        if matches!(st, TStmt::Compound(..)) {
                            appended.insert(l);
                        }
                    } else {
                        bad.insert(l);
                    }
                }
            } else if let TPlaceKind::Index(b, _) = &p.kind {
                if let TPlaceKind::Local(l) = b.kind {
                    if matches!(st, TStmt::Compound(..)) {
                        bad.insert(l);
                    }
                }
            }
        }
        Node::Expr(TExpr {
            kind: TExprKind::Index(b, i),
            ..
        }) => {
            if let TExprKind::Local(l) = b.kind {
                if narrow.contains(&l) {
                    reads.push((l, i));
                }
            }
        }
        _ => {}
    });
    for (l, i) in reads {
        if let Some(&w) = widths.get(&l) {
            if appended.contains(&l)
                && !bad.contains(&l)
                && row_term(i).is_some_and(|(_, stride)| stride == w)
            {
                chosen.widths.insert(l, w);
            }
        }
    }
    chosen
}
