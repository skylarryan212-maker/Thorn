//! Keep an immutable line source and a materialized header when every
//! other observer of the list is a top-level slice loop. The input is still
//! acquired eagerly. Header reads in an earlier while loop can grow the
//! materialized prefix on demand, never scanning a header row twice.
use super::{pat_binds, split_prefix};
use crate::tir::{
    visit_block, visit_stmt, Builtin, ForVars, LocalId, Node, TExpr, TExprKind, TFn, TFor,
    TPlaceKind, TStmt,
};
use crate::types::{Ty, TyKind, TypeTable};
use std::collections::HashSet;

pub(super) struct Plan<'a> {
    pub(super) local: LocalId,
    pub(super) ty: Ty,
    pub(super) src: &'a TExpr,
    pub(super) prefix: i128,
    pub(super) dynamic: bool,
    pub(super) loops: Vec<usize>,
    pub(super) count: usize,
}

fn local_is(e: &TExpr, local: LocalId) -> bool {
    matches!(e.kind,TExprKind::Local(l) if l==local)
}

pub(super) fn scan<'a>(tys: &TypeTable, f: &'a TFn, ss: &'a [TStmt]) -> Option<Plan<'a>> {
    let TStmt::Assign(place, value) = ss.first()? else {
        return None;
    };
    let TExprKind::Builtin(Builtin::Lines, args) = &value.kind else {
        return None;
    };
    let [src] = args.as_slice() else {
        return None;
    };
    let TPlaceKind::Local(local) = place.kind else {
        return None;
    };
    if f.params.contains(&local)
        || !matches!(tys.kind(tys.shallow(place.ty)), TyKind::List(t) if tys.shallow(*t)==Ty::STR)
        || !f.body.stmts.iter().any(|st| std::ptr::eq(st, &ss[0]))
    {
        return None;
    }
    // Keep actual header strings in the original list. A missing index then
    // sees exactly the original length, diagnostics and recovery behavior.
    let mut admitted = HashSet::<*const TExpr>::new();
    let mut loops = Vec::new();
    let mut last = 0;
    let mut prefix = 0;
    let mut dynamic = false;
    for (i, st) in ss.iter().enumerate().skip(1) {
        if let TStmt::For(
            TFor::List {
                vars: ForVars::One(_),
                list,
            },
            _,
        ) = st
        {
            if let TExprKind::Slice(base, _, _) = &list.kind {
                if local_is(base, local) {
                    loops.push(i);
                    admitted.insert(std::ptr::from_ref(base.as_ref()));
                    last = i;
                }
            }
        }
        // An ordinary while condition/body before the first slice may
        // read a variable-length header. Keep guarded for-loops and direct
        // index recovery on stock storage; they can bypass normal reads.
        let header = loops.is_empty() && matches!(st, TStmt::While(..));
        let (mut grows, mut bypass) = (false, false);
        visit_stmt(st, &mut |n| match n {
            Node::Stmt(TStmt::For(..))
            | Node::Expr(TExpr {
                kind: TExprKind::Recover(_),
                ..
            }) => bypass = true,
            Node::Expr(TExpr {
                kind: TExprKind::Index(base, idx),
                ..
            }) if local_is(base, local) => {
                match idx.kind {
                    TExprKind::Int(k @ 0..=7) => prefix = prefix.max(k + 1),
                    TExprKind::Local(_) if header && tys.shallow(idx.ty) == Ty::INT => grows = true,
                    _ => return,
                }
                admitted.insert(std::ptr::from_ref(base.as_ref()));
                last = i;
            }
            _ => {}
        });
        if grows && bypass {
            return None;
        }
        dynamic |= grows;
    }
    if loops.is_empty() {
        return None;
    }
    // Check the whole function, not just the suffix. Ref arguments, loop
    // binders, nested places, closure captures and pattern bindings count.
    let mut invalid = false;
    visit_block(&f.body, &mut |n| match n {
        Node::Expr(e) if local_is(e, local) => {
            invalid |= !admitted.contains(&std::ptr::from_ref(e))
        }
        Node::Place(p) if matches!(p.kind,TPlaceKind::Local(l) if l==local) => {
            invalid |= !std::ptr::eq(place, p)
        }
        Node::Stmt(TStmt::For(h, _)) => invalid |= split_prefix::for_assigns(h, local),
        Node::Stmt(TStmt::Match(_, arms))
        | Node::Expr(TExpr {
            kind: TExprKind::Match(_, arms),
            ..
        }) => {
            let mut binds = HashSet::new();
            for arm in arms {
                pat_binds(&arm.pat, &mut binds);
            }
            invalid |= binds.contains(&local);
        }
        _ => {}
    });
    (!invalid).then_some(Plan {
        local,
        ty: place.ty,
        src,
        prefix,
        dynamic,
        loops,
        count: last + 1,
    })
}

/// The sole reader of this binder must be an ordinal-only character
/// loop or a closed whitespace split at the start of the body. In both
/// cases every observer consumes a span while the source is held.
pub(super) fn borrowed_row(
    tys: &TypeTable,
    f: &TFn,
    stmt: &TStmt,
    ordinals: &HashSet<LocalId>,
) -> bool {
    let TStmt::For(
        header @ TFor::List {
            vars: ForVars::One(row),
            ..
        },
        body,
    ) = stmt
    else {
        return false;
    };
    if f.params.contains(row) {
        return false;
    }
    let ordinal = body.stmts.iter().find_map(|s| match s {
        TStmt::For(TFor::Str { var, s }, _) if local_is(s, *row) && ordinals.contains(var) => {
            Some(s)
        }
        _ => None,
    });
    let Some(source) = ordinal.or_else(|| {
        split_prefix::words(tys, f, &body.stmts)
            .map(|plan| plan.src)
            .filter(|src| local_is(src, *row))
    }) else {
        return false;
    };
    let mut bad = false;
    let mut bound = HashSet::new();
    visit_block(&f.body, &mut |node| match node {
        Node::Expr(e) if local_is(e, *row) => bad |= !std::ptr::eq(e, source),
        Node::Place(p) if matches!(p.kind,TPlaceKind::Local(l) if l==*row) => bad = true,
        Node::Stmt(TStmt::For(h, _)) => {
            bad |= !std::ptr::eq(header, h) && split_prefix::for_assigns(h, *row)
        }
        Node::Stmt(TStmt::Match(_, arms))
        | Node::Expr(TExpr {
            kind: TExprKind::Match(_, arms),
            ..
        }) => arms.iter().for_each(|a| pat_binds(&a.pat, &mut bound)),
        _ => {}
    });
    !bad && !bound.contains(row)
}
