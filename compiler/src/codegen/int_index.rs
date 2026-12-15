//! Private point maps never expose insertion order. Check every occurrence;
//! reject calls with the map, copies, captures, recovery, iteration, order
//! queries and inout access. Accumulators still reject removal (mixed
//! update/erase workloads previously regressed). For lookup tables allow
//! only a standalone pop; the value cannot escape or affect another operand.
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
    removes: bool,
    lookup: bool,
    membership: bool,
}

/// Key and value expressions here may trap, but cannot change anything,
/// observe the map or exit early. A missing accumulator starts from zero
/// without an observable write before evaluation of the RHS.
fn plain(e: &TExpr, l: LocalId) -> bool {
    plain_operand(e) && !reads_roots(e, &[Root::Local(l)])
}

pub(super) fn locals(f: &TFn, t: &TypeTable, allow_erase: bool) -> HashSet<LocalId> {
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
        Node::Stmt(TStmt::Expr(TExpr {
            kind: TExprKind::BuiltinMut(Builtin::MapPop, place, args),
            ..
        })) if allow_erase => {
            if let (TPlaceKind::Local(l), [key]) = (&place.kind, args.as_slice()) {
                if let Some(u) = uses.get_mut(l) {
                    if plain(key, *l) {
                        u.removes = true;
                        u.allowed += 1;
                    }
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
                            u.lookup |= matches!(e.kind, TExprKind::Index(..));
                            u.membership |= matches!(e.kind, TExprKind::Binary(..));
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
            let selected = if u.removes {
                !u.accumulates && u.lookup && u.membership
            } else {
                u.accumulates
            };
            (!recovery && !bad.contains(&l) && u.empty && selected && u.all == u.allowed)
                .then_some(l)
        })
        .collect()
}
