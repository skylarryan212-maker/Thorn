//! Closed uses of a one-byte split can read a prefix and same-delimiter suffix directly.
use super::pat_binds;
use crate::ast::BinOp;
use crate::tir::{
    visit_block, visit_stmt, Builtin, ForVars, LocalId, Node, TExpr, TExprKind, TFn, TFor,
    TPlaceKind, TStmt,
};
use crate::types::{Ty, TyKind, TypeTable};
use std::collections::HashSet;

pub(super) struct Plan<'a> {
    pub(super) local: LocalId,
    pub(super) src: &'a TExpr,
    pub(super) sep: u8,
    pub(super) balance: Option<Balance<'a>>,
    pub(super) count: usize,
}

fn local_is(e: &TExpr, local: LocalId) -> bool {
    matches!(&e.kind, TExprKind::Local(l) if *l == local)
}

fn byte_is(e: &TExpr, sep: u8) -> bool {
    matches!(&e.kind, TExprKind::Str(s) if s.len() == 1 && s.as_bytes()[0] == sep)
}

pub(super) fn join_base(e: &TExpr, local: LocalId, sep: u8) -> Option<&TExpr> {
    let TExprKind::Builtin(Builtin::Join, args) = &e.kind else {
        return None;
    };
    let [slice, delimiter] = args.as_slice() else {
        return None;
    };
    let TExprKind::Slice(base, Some(lo), None) = &slice.kind else {
        return None;
    };
    (byte_is(delimiter, sep) && matches!(&lo.kind, TExprKind::Int(2)) && local_is(base, local))
        .then_some(base.as_ref())
}

pub(super) fn for_assigns(h: &TFor, local: LocalId) -> bool {
    let binds = |vs: &ForVars| match vs {
        ForVars::One(v) => *v == local,
        ForVars::Tuple(vs) => vs.contains(&local),
    };
    match h {
        TFor::Range { var, .. }
        | TFor::Str { var, .. }
        | TFor::Keys { var, .. }
        | TFor::Set { var, .. } => *var == local,
        TFor::List { vars, .. } => binds(vars),
        TFor::Enumerate { index, vars, .. } => *index == local || binds(vars),
        TFor::Items { key, value, .. } => *key == local || *value == local,
    }
}

/// Exact two-field read: evaluate both positive indexes and parse the
/// signed amount before creating a default entry. No control flow, calls,
/// recovery, extra reads or nested target can observe an intermediate map.
pub(super) struct Balance<'a> {
    pub(super) target: &'a crate::tir::TPlace,
    pub(super) op: BinOp,
    pub(super) field: &'a TExpr,
    pub(super) value: &'a TExpr,
}

fn balance<'a>(tys: &TypeTable, f: &TFn, local: LocalId, stmt: &'a TStmt) -> Option<Balance<'a>> {
    fn field(e: &TExpr, local: LocalId) -> Option<i128> {
        let TExprKind::Index(base, idx) = &e.kind else {
            return None;
        };
        let TExprKind::Int(i @ (0 | 1)) = idx.kind else {
            return None;
        };
        local_is(base, local).then_some(i)
    }

    let TStmt::Compound(target, op @ (BinOp::Add | BinOp::Sub), value) = stmt else {
        return None;
    };
    let TPlaceKind::Index(base, key) = &target.kind else {
        return None;
    };
    let TPlaceKind::Local(map) = base.kind else {
        return None;
    };
    let TyKind::Map(k, v) = tys.kind(tys.shallow(base.ty)) else {
        return None;
    };
    if f.params.contains(&map)
        || tys.shallow(*k) != Ty::STR
        || tys.shallow(*v) != Ty::INT
        || tys.shallow(value.ty) != Ty::INT
    {
        return None;
    }
    let TExprKind::Builtin(Builtin::ToInt, args) = &value.kind else {
        return None;
    };
    let [amount] = args.as_slice() else {
        return None;
    };
    if field(key, local)? == field(amount, local)? {
        return None;
    }
    Some(Balance {
        target,
        op: *op,
        field: amount,
        value,
    })
}

pub(super) fn scan<'a>(tys: &TypeTable, f: &'a TFn, ss: &'a [TStmt]) -> Option<Plan<'a>> {
    let TStmt::Assign(place, value) = ss.first()? else {
        return None;
    };
    let TPlaceKind::Local(local) = &place.kind else {
        return None;
    };
    let local = *local;
    if f.params.contains(&local)
        || !matches!(tys.kind(tys.shallow(place.ty)), TyKind::List(t) if tys.shallow(*t) == Ty::STR)
    {
        return None;
    }
    let TExprKind::Builtin(Builtin::SplitSep, args) = &value.kind else {
        return None;
    };
    let [src, delim] = args.as_slice() else {
        return None;
    };
    let TExprKind::Str(s) = &delim.kind else {
        return None;
    };
    let [sep] = s.as_bytes() else {
        return None;
    };
    let sep = *sep;
    let mut admitted = HashSet::<*const TExpr>::new();
    let mut last = None;
    let mut blocked = None;
    let mut has_join = false;
    for (i, st) in ss.iter().enumerate().skip(1) {
        visit_stmt(st, &mut |n| match n {
            Node::Expr(e) => {
                let base = match &e.kind {
                    TExprKind::Index(base, idx)
                        if local_is(base, local) && matches!(&idx.kind, TExprKind::Int(0 | 1)) =>
                    {
                        Some(base.as_ref())
                    }
                    _ => {
                        let base = join_base(e, local, sep);
                        has_join |= base.is_some();
                        base
                    }
                };
                if let Some(base) = base {
                    admitted.insert(std::ptr::from_ref(base));
                    last = Some(i);
                }
                let bypasses_hook = match &e.kind {
                    TExprKind::Recover(_)
                    | TExprKind::Try(_)
                    | TExprKind::OrElse(..)
                    | TExprKind::Match(..) => true,
                    TExprKind::Builtin(Builtin::Print, v) => {
                        matches!(v.as_slice(), [only] if join_base(only, local, sep).is_some())
                    }
                    _ => false,
                };
                if bypasses_hook {
                    blocked.get_or_insert(i);
                }
            }
            Node::Stmt(TStmt::For(..) | TStmt::While(..) | TStmt::Match(..)) => {
                blocked.get_or_insert(i);
            }
            _ => {}
        });
    }
    let last = last?;
    if blocked.is_some_and(|i| i <= last) {
        return None;
    }
    let balance = if has_join {
        None
    } else {
        if last != 1 || !matches!(src.kind, TExprKind::Local(_)) {
            return None;
        }
        Some(balance(tys, f, local, &ss[1])?)
    };
    closed(f, place, local, &admitted).then_some(Plan {
        local,
        src,
        sep,
        balance,
        count: last + 1,
    })
}

pub(super) fn closed(
    f: &TFn,
    place: &crate::tir::TPlace,
    local: LocalId,
    admitted: &HashSet<*const TExpr>,
) -> bool {
    let mut invalid = false;
    let mut saw_def = false;
    visit_block(&f.body, &mut |n| match n {
        Node::Expr(e) if local_is(e, local) => {
            invalid |= !admitted.contains(&std::ptr::from_ref(e))
        }
        Node::Place(p) if matches!(&p.kind, TPlaceKind::Local(l) if *l == local) => {
            saw_def |= std::ptr::eq(place, p);
            invalid |= !std::ptr::eq(place, p);
        }
        Node::Stmt(TStmt::For(h, _)) => invalid |= for_assigns(h, local),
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
    saw_def && !invalid
}

/// The only admitted consumers of a whitespace field. No argument of
/// these shapes can mutate the source, skip a sibling check or recover.
pub(super) enum WordUse<'a> {
    Integer,
    Equals(&'a str, bool),
}

pub(super) fn word_use<'a>(tys: &TypeTable, e: &'a TExpr) -> Option<(&'a TExpr, WordUse<'a>)> {
    let int = tys.shallow(e.ty) == Ty::INT;
    match &e.kind {
        TExprKind::Builtin(Builtin::ToInt, args) if int && args.len() == 1 => {
            Some((&args[0], WordUse::Integer))
        }
        TExprKind::Convert(x, None) if int => Some((x, WordUse::Integer)),
        TExprKind::Binary(op @ (BinOp::Eq | BinOp::Ne), a, b) => {
            let (test, lit) = match (&a.kind, &b.kind) {
                (TExprKind::Str(s), _) => (b, s),
                (_, TExprKind::Str(s)) => (a, s),
                _ => return None,
            };
            Some((test, WordUse::Equals(lit, *op == BinOp::Ne)))
        }
        _ => None,
    }
}

pub(super) struct Words<'a> {
    pub(super) local: LocalId,
    pub(super) src: &'a TExpr,
    pub(super) count: usize,
    pub(super) limit: i128,
}

/// Keep only a bounded prefix of a whitespace split. Stop as soon as
/// all requested fields were found. A missing field remains unchecked
/// until its original expression executes, on the original branch.
pub(super) fn words<'a>(tys: &TypeTable, f: &'a TFn, ss: &'a [TStmt]) -> Option<Words<'a>> {
    let TStmt::Assign(place, value) = ss.first()? else {
        return None;
    };
    let TPlaceKind::Local(local) = place.kind else {
        return None;
    };
    let TExprKind::Builtin(Builtin::Split, args) = &value.kind else {
        return None;
    };
    let [src] = args.as_slice() else { return None };
    if f.params.contains(&local)
        || !matches!(src.kind, TExprKind::Local(_))
        || !matches!(tys.kind(tys.shallow(place.ty)),TyKind::List(t) if tys.shallow(*t)==Ty::STR)
    {
        return None;
    }
    let mut admitted = HashSet::new();
    let mut last = None;
    let mut limit = 0;
    let mut blocked = None;
    for (i, st) in ss.iter().enumerate().skip(1) {
        visit_stmt(st, &mut |n| match n {
            Node::Expr(e) => {
                if let Some((test, _)) = word_use(tys, e) {
                    if let TExprKind::Index(base, index) = &test.kind {
                        if let TExprKind::Int(k @ 0..=3) = index.kind {
                            if local_is(base, local) {
                                admitted.insert(std::ptr::from_ref(base.as_ref()));
                                limit = limit.max(k + 1);
                                last = Some(i);
                            }
                        }
                    }
                }
                if matches!(
                    e.kind,
                    TExprKind::Recover(_)
                        | TExprKind::Try(_)
                        | TExprKind::OrElse(..)
                        | TExprKind::Match(..)
                ) {
                    blocked.get_or_insert(i);
                }
            }
            Node::Stmt(TStmt::For(..) | TStmt::While(..) | TStmt::Match(..)) => {
                blocked.get_or_insert(i);
            }
            _ => {}
        });
    }
    let last = last?;
    (admitted.len() >= 2 && blocked.is_none_or(|i| i > last) && closed(f, place, local, &admitted))
        .then_some(Words {
            local,
            src,
            count: last + 1,
            limit,
        })
}

/// The caller already proved that this is the only standard-input read.
/// The active word can be a view into that block only if the binder never
/// escapes its iteration. Check every reference across the whole function.
pub(super) fn streamed_word(
    tys: &TypeTable,
    f: &TFn,
    source: &TExpr,
    id: LocalId,
    body: &crate::tir::TBlock,
) -> bool {
    let mut admitted = HashSet::new();
    let mut invalid = false;
    visit_block(body, &mut |n| match n {
        Node::Expr(e) => {
            if let Some((x, _)) = word_use(tys, e) {
                if local_is(x, id) {
                    admitted.insert(std::ptr::from_ref(x));
                }
            }
            invalid |= matches!(
                e.kind,
                TExprKind::Recover(_)
                    | TExprKind::Try(_)
                    | TExprKind::OrElse(..)
                    | TExprKind::Match(..)
            );
        }
        Node::Stmt(TStmt::For(..) | TStmt::While(..) | TStmt::Match(..)) => invalid = true,
        _ => {}
    });
    !invalid && !admitted.is_empty() && closed_binder(f, source, id, &admitted)
}

pub(super) fn closed_binder(
    f: &TFn,
    source: &TExpr,
    id: LocalId,
    admitted: &HashSet<*const TExpr>,
) -> bool {
    let mut invalid = f.params.contains(&id);
    let mut saw_def = false;
    visit_block(&f.body, &mut |n| match n {
        Node::Expr(e) if local_is(e, id) => invalid |= !admitted.contains(&std::ptr::from_ref(e)),
        Node::Place(p) if matches!(p.kind, TPlaceKind::Local(l) if l==id) => invalid = true,
        Node::Stmt(TStmt::For(h, _)) if for_assigns(h, id) => {
            if matches!(h,TFor::List {list,..} if std::ptr::eq(list,source)) {
                saw_def = true;
            } else {
                invalid = true;
            }
        }
        Node::Stmt(TStmt::Match(_, arms))
        | Node::Expr(TExpr {
            kind: TExprKind::Match(_, arms),
            ..
        }) => {
            let mut binds = HashSet::new();
            for arm in arms {
                pat_binds(&arm.pat, &mut binds);
            }
            invalid |= binds.contains(&id);
        }
        _ => {}
    });
    saw_def && !invalid
}
