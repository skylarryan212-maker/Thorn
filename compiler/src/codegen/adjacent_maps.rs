//! A one-use named [int] produced by an adjacent, exact-length map
//! can supply the next map's result storage. Keep both ordinary passes:
//! interleaving even two scalar callbacks would change which error wins.
use super::{folds, pat_binds, Fx, Gen};
use crate::tir::{
    visit_block, visit_expr, Builtin, LocalId, Node, TExpr, TExprKind as E, TPlaceKind, TStmt,
};
use crate::types::{Ty, TyKind};
use std::collections::HashSet;

fn ints(g: &Gen<'_>, ty: Ty) -> bool {
    matches!(g.kind(ty), TyKind::List(t) if g.kind(t) == TyKind::Int)
}

/// Only the ordinary, flat, integer-to-integer, exactly sized map. No
/// parser buffers, slices, views, effects, environment reads or calls.
fn stage<'a>(g: &Gen<'_>, fx: &Fx<'_>, stmt: &'a TStmt) -> Option<(LocalId, &'a TExpr)> {
    let TStmt::Assign(dst, value) = stmt else {
        return None;
    };
    let TPlaceKind::Local(local) = dst.kind else {
        return None;
    };
    let E::Builtin(Builtin::MapF(fid), args) = &value.kind else {
        return None;
    };
    let [src, callback] = args.as_slice() else {
        return None;
    };
    if !matches!(src.kind, E::Local(_) | E::Builtin(Builtin::Range, _))
        || !ints(g, src.ty)
        || !ints(g, dst.ty)
        || !ints(g, value.ty)
        || fx.f.locals[local as usize].0.starts_with('$')
        || fx.f.params.contains(&local)
        || fx.inout.contains(&local)
        || fx.stacks.contains(&local)
        || fx.narrow.contains(&local)
        || fx.int_indices.contains(&local)
        || fx.packed_heaps.contains(&local)
        || fx.folds.contains_key(&local)
        || !matches!(&callback.kind, E::MakeClosure(v) if v.is_empty())
    {
        return None;
    }
    let f = &g.fns[*fid as usize];
    let [p] = f.params.as_slice() else {
        return None;
    };
    if f.env.is_none()
        || !f.body.stmts.is_empty()
        || f.inout.iter().any(|&b| b)
        || g.kind(f.ret) != TyKind::Int
        || g.kind(f.locals[*p as usize].1) != TyKind::Int
    {
        return None;
    }
    let mut scalar = true;
    visit_expr(f.body.value.as_deref()?, &mut |n| {
        let Node::Expr(x) = n else {
            scalar = false;
            return;
        };
        scalar &= matches!(g.kind(x.ty), TyKind::Int | TyKind::Bool)
            && match &x.kind {
                E::Local(l) => l == p,
                E::Bool(_)
                | E::Int(_)
                | E::Unary(..)
                | E::Binary(..)
                | E::And(..)
                | E::Or(..)
                | E::Cond(..) => true,
                _ => false,
            };
    });
    scalar.then_some((local, src))
}

/// Index by statement, not variable name or span. The caller also requires
/// that the preceding statement took the ordinary path, not a grouped emitter.
pub(super) fn plan(g: &Gen<'_>, fx: &Fx<'_>, stmts: &[TStmt]) -> Vec<Option<*const TExpr>> {
    if !g.hosted
        || g.c_library
        || g.tasks
        || g.has_no_alloc
        || g.breakpoint.is_some()
        || !g.src.imports.is_empty()
        || g.src.files().len() != 1
    {
        return Vec::new();
    }
    let mut pairs = Vec::new();
    for (i, pair) in stmts.windows(2).enumerate() {
        let Some((a, _)) = stage(g, fx, &pair[0]) else {
            continue;
        };
        let Some((b, input)) = stage(g, fx, &pair[1]) else {
            continue;
        };
        if a != b && matches!(input.kind,E::Local(l) if l==a) {
            pairs.push((i + 1, a, b, std::ptr::from_ref(input)));
        }
    }
    if pairs.is_empty() {
        return Vec::new();
    }

    // Exactly one local definition plus its sole direct read. The visitor
    // includes closure construction, place bases and alternative paths.
    // Loop variables and pattern bindings need their own exclusion.
    let mut uses = vec![(u8::MAX, u8::MAX); fx.f.locals.len()];
    for &l in &fx.owned_locals {
        uses[l as usize] = (0, 0);
    }
    let mut bound = HashSet::new();
    visit_block(&fx.f.body, &mut |node| match node {
        Node::Expr(e) => match &e.kind {
            E::Local(l) => {
                let n = &mut uses[*l as usize].0;
                *n = n.saturating_add(1);
            }
            E::Match(_, arms) => {
                for a in arms {
                    pat_binds(&a.pat, &mut bound);
                }
            }
            _ => {}
        },
        Node::Place(p) => {
            if let TPlaceKind::Local(l) = p.kind {
                let n = &mut uses[l as usize].1;
                *n = n.saturating_add(1);
            }
        }
        Node::Stmt(TStmt::For(h, _)) => bound.extend(folds::for_bound(h)),
        Node::Stmt(TStmt::Match(_, arms)) => {
            for a in arms {
                pat_binds(&a.pat, &mut bound);
            }
        }
        _ => {}
    });
    let mut by_stmt = vec![None; stmts.len()];
    for (i, a, b, node) in pairs {
        if uses[a as usize] == (1, 1)
            && uses[b as usize].1 == 1
            && !bound.contains(&a)
            && !bound.contains(&b)
        {
            by_stmt[i] = Some(node);
        }
    }
    by_stmt
}
