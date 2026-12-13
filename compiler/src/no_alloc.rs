//! Verify a deliberately narrow numerical subset after monomorphization.
//! A marked entry checks buffer uniqueness before work starts. Only that entry
//! has buffers: helpers operate on scalars and cannot introduce a second owner.
use crate::diag::{Diag, Result, Span};
use crate::tir::*;
use crate::types::{Ty, TyKind, TypeTable};
use std::collections::HashSet;

pub fn check(t: &TypeTable, fns: &[TFn]) -> Result<()> {
    let mut todo: Vec<_> = fns
        .iter()
        .enumerate()
        .filter(|(_, f)| f.no_alloc)
        .map(|(i, _)| i)
        .collect();
    let mut seen = HashSet::new();
    while let Some(i) = todo.pop() {
        if !seen.insert(i) {
            continue;
        }
        body(t, &fns[i], &mut todo)?;
    }
    Ok(())
}

fn reject(span: Span, what: &str) -> Diag {
    Diag::new(span, format!("no_alloc cannot verify {what}"))
        .help("prepare buffers outside the call; use scalar helpers and index unique & buffers in the marked function")
}

fn body(t: &TypeTable, f: &TFn, todo: &mut Vec<usize>) -> Result<()> {
    let scalar = |ty| {
        matches!(
            t.kind(ty),
            TyKind::Int | TyKind::Float | TyKind::Num(_) | TyKind::Bool
        )
    };
    if !(scalar(f.ret) || f.ret == Ty::UNIT) {
        return Err(reject(f.span, "a non-scalar return"));
    }
    let mut buffers = HashSet::new();
    for (&l, &inout) in f.params.iter().zip(&f.inout) {
        let ty = f.locals[l as usize].1;
        if inout && matches!(t.kind(ty), TyKind::List(e) if scalar(*e)) {
            buffers.insert(l);
        } else if !scalar(ty) {
            return Err(reject(
                f.span,
                "a non-scalar parameter other than a flat & buffer",
            ));
        }
    }
    // Parent before child: a buffer may only appear as the base of a read
    // or length query. A new use of a list must be evaluated explicitly.
    let mut reads = HashSet::new();
    let mut failure = None;
    visit_block(&f.body, &mut |node| {
        if failure.is_some() {
            return;
        }
        use TExprKind as E;
        let reason = match node {
            Node::Stmt(s) => match s {
                TStmt::For(TFor::Range { .. }, _)
                | TStmt::If(..)
                | TStmt::While(..)
                | TStmt::Break
                | TStmt::Continue
                | TStmt::Expr(_)
                | TStmt::Return(_) => return,
                TStmt::Assign(p, _) | TStmt::Compound(p, _, _) if scalar(p.ty) => return,
                _ => (f.span, "buffer rebinding, matching or non-range iteration"),
            },
            Node::Place(p) => match p.kind {
                TPlaceKind::Local(_) | TPlaceKind::Index(..) => return,
                _ => (f.span, "a non-local write"),
            },
            Node::Expr(e) => match &e.kind {
                E::Local(l) if buffers.contains(l) && reads.contains(&std::ptr::from_ref(e)) => {
                    return
                }
                E::Ref(p) if scalar(e.ty) && matches!(p.kind, TPlaceKind::Local(_)) => return,
                E::Ref(_) => (
                    e.span,
                    "passing a buffer or element by reference to another function",
                ),
                E::Builtin(Builtin::Native(_), _) => (e.span, "an external call"),
                E::CallFn(..) | E::CallClosure(..) => (e.span, "an indirect call"),
                E::BuiltinMut(..) => (e.span, "a resizing or mutating builtin"),
                E::Global(_) => (e.span, "a global read"),
                _ if !scalar(e.ty) && e.ty != Ty::UNIT => (e.span, "a non-scalar expression"),
                E::Index(base, _) => {
                    reads.insert(std::ptr::from_ref(base.as_ref()));
                    return;
                }
                E::Builtin(Builtin::Len, args) => {
                    reads.insert(std::ptr::from_ref(&args[0]));
                    return;
                }
                E::Builtin(b, _) => {
                    use Builtin::*;
                    match b {
                        Abs | Sqrt | Floor | Ceil | Round | Sin | Cos | Tan | Atan2 | Exp | Log
                        | Pi | Min2 | Max2 | ToInt | ToFloatB => return,
                        _ => (e.span, "this builtin or I/O"),
                    }
                }
                E::Call(id, _) => {
                    todo.push(*id as usize);
                    return;
                }
                E::Local(_)
                | E::Int(_)
                | E::Float(_)
                | E::Bool(_)
                | E::Unit
                | E::ToFloat(_)
                | E::Convert(_, None)
                | E::Truthy(_)
                | E::Unary(..)
                | E::Binary(..)
                | E::And(..)
                | E::Or(..)
                | E::Cond(..)
                | E::If(..) => return,
                _ => (e.span, "this operation"),
            },
        };
        failure = Some(reject(reason.0, reason.1));
    });
    if let Some(err) = failure {
        return Err(err);
    }
    if f.locals
        .iter()
        .enumerate()
        .any(|(i, (_, ty))| !scalar(*ty) && !buffers.contains(&(i as LocalId)))
    {
        return Err(reject(f.span, "a non-scalar local"));
    }
    Ok(())
}
