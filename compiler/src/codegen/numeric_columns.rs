//! Closed, numeric projections of a whitespace split. Each column walks
//! forward once, visiting the same elements in the same order as range(n).map.
//! No reordering of conversions, no eager parsing, no borrowed string escaping.
use super::{pat_binds, split_prefix};
use crate::ast::BinOp;
use crate::diag::Span;
use crate::tir::{
    visit_block, visit_stmt, Builtin as B, LocalId, Node, TExpr, TExprKind as E, TFn, TPlaceKind,
    TStmt,
};
use crate::types::{Ty, TyKind, TypeTable};
use std::collections::HashSet;

pub(super) struct Plan<'a> {
    pub(super) local: LocalId,
    pub(super) ty: Ty,
    pub(super) src: &'a TExpr,
    pub(super) prefix: i128,
    pub(super) maps: Vec<(usize, Column<'a>)>,
}

pub(super) struct Column<'a> {
    pub(super) dest: LocalId,
    pub(super) list_ty: Ty,
    pub(super) projection: B,
    pub(super) range: &'a TExpr,
    pub(super) offset: Option<(i128, Span)>,
    pub(super) stride: Option<(i128, Span)>,
    pub(super) index_span: Span,
    pub(super) parse_span: Span,
    pub(super) parse: &'static str,
    capture: &'a TExpr,
}

fn local_is(e: &TExpr, l: LocalId) -> bool {
    matches!(e.kind,E::Local(v) if v==l)
}

/// Peel at most one literal on each side of a checked, nonnegative
/// offset + positive_stride * parameter. Include the original operation span.
type Term<'a> = (Option<(i128, Span)>, &'a TExpr);
fn peel<'a>(t: &TypeTable, expr: &'a TExpr, op: BinOp, minimum: i128) -> Option<Term<'a>> {
    if t.shallow(expr.ty) != Ty::INT {
        return None;
    }
    if let E::Binary(kind, a, b) = &expr.kind {
        if *kind == op {
            for (lit, rest) in [(a, b), (b, a)] {
                if let E::Int(n) = lit.kind {
                    if (minimum..=i64::MAX as i128).contains(&n) && t.shallow(lit.ty) == Ty::INT {
                        return Some((Some((n, expr.span)), rest.as_ref()));
                    }
                }
            }
            return None;
        }
    }
    Some((None, expr))
}

fn column<'a>(t: &TypeTable, fns: &[TFn], stmt: &'a TStmt, local: LocalId) -> Option<Column<'a>> {
    let TStmt::Assign(place, value) = stmt else {
        return None;
    };
    let TPlaceKind::Local(dest) = place.kind else {
        return None;
    };
    let E::Builtin(projection @ B::MapF(fid), args) = &value.kind else {
        return None;
    };
    let [range, closure] = args.as_slice() else {
        return None;
    };
    let E::Builtin(B::Range, bounds) = &range.kind else {
        return None;
    };
    let [end] = bounds.as_slice() else {
        return None;
    };
    if !matches!(end.kind, E::Int(_) | E::Local(_)) || t.shallow(end.ty) != Ty::INT {
        return None;
    }
    let E::MakeClosure(cs) = &closure.kind else {
        return None;
    };
    let [capture] = cs.as_slice() else {
        return None;
    };
    if !local_is(capture, local) {
        return None;
    }
    let lambda = &fns[*fid as usize];
    let [var] = lambda.params.as_slice() else {
        return None;
    };
    let convert = lambda
        .body
        .value
        .as_deref()
        .filter(|_| lambda.body.stmts.is_empty())?;
    let word = match &convert.kind {
        E::Builtin(B::ToInt | B::ToFloatB, args) if args.len() == 1 => &args[0],
        E::Convert(x, None) => x.as_ref(),
        _ => return None,
    };
    let parse = match t.shallow(convert.ty) {
        Ty::INT => "int",
        Ty::FLOAT => "float",
        _ => return None,
    };
    let E::Index(base, index) = &word.kind else {
        return None;
    };
    if t.shallow(word.ty) != Ty::STR || !matches!(base.kind, E::Capture(0)) {
        return None;
    }
    let (offset, rest) = peel(t, index, BinOp::Add, 0)?;
    let (stride, rest) = peel(t, rest, BinOp::Mul, 1)?;
    if !local_is(rest, *var) || t.shallow(rest.ty) != Ty::INT {
        return None;
    }
    Some(Column {
        dest,
        list_ty: place.ty,
        projection: *projection,
        range,
        offset,
        stride,
        index_span: word.span,
        parse_span: convert.span,
        parse,
        capture,
    })
}

pub(super) fn scan<'a>(
    t: &TypeTable,
    fns: &[TFn],
    f: &'a TFn,
    ss: &'a [TStmt],
) -> Option<Plan<'a>> {
    let TStmt::Assign(place, value) = ss.first()? else {
        return None;
    };
    let E::Builtin(B::Split, args) = &value.kind else {
        return None;
    };
    let [src] = args.as_slice() else {
        return None;
    };
    let TPlaceKind::Local(local) = place.kind else {
        return None;
    };
    if f.params.contains(&local)
        || !matches!(t.kind(t.shallow(place.ty)),TyKind::List(ty) if t.shallow(*ty)==Ty::STR)
        || !f.body.stmts.iter().any(|s| std::ptr::eq(s, &ss[0]))
    {
        return None;
    }
    let mut admitted = HashSet::<*const TExpr>::new();
    let mut maps = vec![];
    let mut prefix = 0;
    for (i, stmt) in ss.iter().enumerate().skip(1) {
        if let Some(c) = column(t, fns, stmt, local) {
            admitted.insert(std::ptr::from_ref(c.capture));
            maps.push((i, c));
            if maps.len() > 4 {
                return None;
            } // Bound repeat scans of a large source.
        }
        visit_stmt(stmt, &mut |n| {
            if let Node::Expr(TExpr {
                kind: E::Index(base, idx),
                ..
            }) = n
            {
                if let E::Int(k @ 0..=7) = idx.kind {
                    if local_is(base, local) {
                        admitted.insert(std::ptr::from_ref(base.as_ref()));
                        prefix = prefix.max(k + 1);
                    }
                }
            }
        });
    }
    if maps.is_empty() {
        return None;
    }
    // Only direct literal indexes on the tiny materialized header and the
    // explicitly recognized immediate closure captures may observe the list.
    let mut invalid = false;
    visit_block(&f.body, &mut |n| match n {
        Node::Expr(e) if local_is(e, local) => {
            invalid |= !admitted.contains(&std::ptr::from_ref(e))
        }
        Node::Place(p) if matches!(p.kind,TPlaceKind::Local(l) if l==local) => {
            invalid |= !std::ptr::eq(p, place)
        }
        Node::Stmt(TStmt::For(h, _)) => invalid |= split_prefix::for_assigns(h, local),
        Node::Stmt(TStmt::Match(_, arms))
        | Node::Expr(TExpr {
            kind: E::Match(_, arms),
            ..
        }) => {
            let mut binds = HashSet::new();
            for a in arms {
                pat_binds(&a.pat, &mut binds);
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
        maps,
    })
}
