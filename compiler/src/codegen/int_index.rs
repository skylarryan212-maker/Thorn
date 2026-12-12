//! A private integer accumulator map never exposes its insertion order.
//! Recognize all occurrences, not just a hot loop. Only empty construction,
//! reads, insertion, updates, membership and length are supported. No calls with the
//! map, copies, captures, recovery, iteration, order queries or inout access.
//! Keep maps with removal on the ordinary path: back-shifting an evicted
//! cluster regressed several sliding-window workloads, even at modest load.
use super::{pat_binds, plain_operand, reads_roots, split_prefix};
use crate::ast::BinOp;
use crate::tir::*;
use crate::types::{TyKind, TypeTable};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
struct Uses {
    all: usize,
    allowed: usize,
    empty: bool,
    accumulates: bool,
}

/// Key and value expressions here may trap, but cannot change anything,
/// observe the map or exit early. A missing accumulator starts from zero
/// without an observable write before evaluation of the RHS.
fn plain(e: &TExpr, l: LocalId) -> bool {
    plain_operand(e) && !reads_roots(e, &[Root::Local(l)])
}

pub(super) fn locals(f: &TFn, t: &TypeTable) -> HashSet<LocalId> {
    let mut uses = HashMap::<LocalId, Uses>::new();
    for (i, (_, ty)) in f.locals.iter().enumerate() {
        let id = i as LocalId;
        let TyKind::Map(k, v) = t.kind(t.shallow(*ty)) else {
            continue;
        };
        if !f.params.contains(&id)
            && matches!(t.kind(t.shallow(*k)), TyKind::Int)
            && matches!(t.kind(t.shallow(*v)), TyKind::Int)
        {
            uses.insert(id, Uses::default());
        }
    }
    if uses.is_empty() {
        return HashSet::new();
    }
    let mut bad = HashSet::new();
    let mut recovery = false;
    visit_block(&f.body, &mut |node| match node {
        Node::Place(p) => {
            if let TPlaceKind::Local(l) = p.kind {
                if let Some(u) = uses.get_mut(&l) {
                    u.all += 1;
                }
            }
        }
        Node::Stmt(TStmt::For(h, _)) => {
            for &l in uses.keys() {
                if split_prefix::for_assigns(h, l) {
                    bad.insert(l);
                }
            }
        }
        Node::Stmt(TStmt::Match(_, arms))
        | Node::Expr(TExpr {
            kind: TExprKind::Match(_, arms),
            ..
        }) => {
            for a in arms {
                pat_binds(&a.pat, &mut bad);
            }
        }
        Node::Stmt(TStmt::Assign(
            TPlace {
                kind: TPlaceKind::Local(l),
                ..
            },
            rhs,
        )) if matches!(&rhs.kind,TExprKind::Map(items) if items.is_empty()) => {
            if let Some(u) = uses.get_mut(l) {
                u.allowed += 1;
                u.empty = true;
            }
        }
        Node::Stmt(
            s @ (TStmt::Assign(dest, v) | TStmt::Compound(dest, BinOp::Add | BinOp::Sub, v)),
        ) => {
            let TPlaceKind::Index(base, key) = &dest.kind else {
                return;
            };
            let TPlaceKind::Local(l) = base.kind else {
                return;
            };
            if let Some(u) = uses.get_mut(&l) {
                if plain(key, l) && plain(v, l) {
                    u.allowed += 1;
                    u.accumulates |= matches!(s, TStmt::Compound(..));
                }
            }
        }
        Node::Expr(e) => match &e.kind {
            TExprKind::Local(l) => {
                if let Some(u) = uses.get_mut(l) {
                    u.all += 1;
                }
            }
            TExprKind::Builtin(Builtin::Len, a) if a.len() == 1 => {
                if let TExprKind::Local(l) = a[0].kind {
                    if let Some(u) = uses.get_mut(&l) {
                        u.allowed += 1;
                    }
                }
            }
            TExprKind::Index(map, key) | TExprKind::Binary(BinOp::In | BinOp::NotIn, key, map) => {
                if let TExprKind::Local(l) = map.kind {
                    if let Some(u) = uses.get_mut(&l) {
                        if plain(key, l) {
                            u.allowed += 1;
                        }
                    }
                }
            }
            TExprKind::Recover(_) | TExprKind::Try(_) | TExprKind::OrElse(..) => recovery = true,
            _ => {}
        },
        _ => {}
    });
    uses.into_iter()
        .filter_map(|(l, u)| {
            (!recovery && !bad.contains(&l) && u.empty && u.accumulates && u.all == u.allowed)
                .then_some(l)
        })
        .collect()
}
