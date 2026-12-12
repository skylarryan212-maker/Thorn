//! One checked byte lookup per comparison in small, read-only character
//! scans. Guard the outer source and one stable indexed string at run time.
//! Keep both the character value and every original index check.
use crate::ast::BinOp;
use crate::tir::{
    visit_block, Builtin, LocalId, Node, TBlock, TExpr, TExprKind as E, TPlaceKind, TStmt,
};
use crate::types::{Ty, TypeTable};

/// A comparison between the loop variable and an indexed local string.
/// The other operand is a plain integer variable or literal: no calls, early
/// exits, mutation, or ordering hazards. Index bounds still require rt_index.
pub(super) fn pair<'a>(
    t: &TypeTable,
    var: LocalId,
    a: &'a TExpr,
    b: &'a TExpr,
) -> Option<(LocalId, &'a TExpr, &'a TExpr)> {
    let (local, access) = if matches!(a.kind,E::Local(v) if v==var) {
        (a, b)
    } else {
        (b, a)
    };
    if !matches!(local.kind,E::Local(v) if v==var) {
        return None;
    }
    let E::Index(base, index) = &access.kind else {
        return None;
    };
    let E::Local(pattern) = base.kind else {
        return None;
    };
    (pattern != var
        && t.shallow(base.ty) == Ty::STR
        && t.shallow(index.ty) == Ty::INT
        && matches!(index.kind, E::Local(_) | E::Int(_)))
    .then_some((pattern, index.as_ref(), access))
}

#[derive(Clone, Copy)]
pub(super) struct Scan {
    pub(super) pattern: LocalId,
    pub(super) final_only: bool,
}

/// The bounded scalar fragment cannot rebind either string, leave borrowed
/// temporaries or break the loop early. With repeated comparisons keep the
/// real binder up to date in case it has other reads. For a single dynamic
/// comparison require a closed binder, two distinct local strings and no
/// nested loops: load a byte at its use and bind only the last character.
pub(super) fn scan(t: &TypeTable, var: LocalId, src: &TExpr, body: &TBlock) -> Option<Scan> {
    let mut pattern = None;
    let mut ok = true;
    let mut comparisons = 0;
    let mut reads = 0;
    let mut nested = false;
    let mut variable_index = false;
    let mut cost = 0;
    visit_block(body, &mut |n| {
        cost += 1;
        if matches!(n,Node::Expr(e) if matches!(e.kind,E::Local(l) if l==var)) {
            reads += 1;
        }
        nested |= matches!(n, Node::Stmt(TStmt::While(..)));
        match n {
            Node::Stmt(
                TStmt::If(..)
                | TStmt::While(..)
                | TStmt::Assign(..)
                | TStmt::Compound(..)
                | TStmt::Continue,
            ) => {}
            Node::Place(p)
                if matches!(p.kind, TPlaceKind::Local(_))
                    && matches!(t.shallow(p.ty), Ty::INT | Ty::BOOL) => {}
            Node::Expr(e) => match &e.kind {
                E::Binary(BinOp::Eq | BinOp::Ne, a, b) => {
                    if let Some((l, idx, _)) = pair(t, var, a, b) {
                        variable_index |= matches!(idx.kind, E::Local(_));
                        if let Some(old) = pattern {
                            ok &= old == l;
                        }
                        pattern = Some(l);
                        comparisons += 1;
                    }
                }
                E::Int(_)
                | E::Bool(_)
                | E::Local(_)
                | E::Index(..)
                | E::Unary(..)
                | E::Binary(..)
                | E::And(..)
                | E::Or(..)
                | E::Truthy(_)
                | E::Builtin(Builtin::Len, _) => {}
                _ => ok = false,
            },
            _ => ok = false,
        }
    });
    let pattern = pattern?;
    let final_only = comparisons == 1
        && reads == 1
        && !nested
        && variable_index
        && matches!(src.kind,E::Local(l) if l!=pattern && l!=var);
    (ok && cost <= 96 && (comparisons >= 2 || final_only)).then_some(Scan {
        pattern,
        final_only,
    })
}
