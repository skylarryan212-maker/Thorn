//! A worker may use its message, copied scalar environment, task controls and
//! worker-local data. Check the resolved call graph, not names or annotations.
use crate::diag::{Diag, Result};
use crate::tir::*;
use crate::types::{Num, Ty, TyKind, TypeTable};
use std::collections::HashSet;

pub fn check(types: &TypeTable, fns: &[TFn], bindings: &[crate::native::Binding]) -> Result<()> {
    let mut seen = HashSet::new();
    let mut work = Vec::new();
    let mut error = None;
    for f in fns {
        visit_block(&f.body, &mut |n| {
            let Node::Expr(TExpr {
                kind:
                    TExprKind::Builtin(
                        Builtin::Task(
                            op @ (TaskOp::Map(id)
                            | TaskOp::MapF32(id)
                            | TaskOp::Serve(id)
                            | TaskOp::Stream(id)),
                        ),
                        args,
                    ),
                ..
            }) = n
            else {
                return;
            };
            let job = &args[4];
            if types.is_managed(job.ty) || !matches!(types.kind(job.ty), TyKind::Closure(_)) {
                let help = if matches!(op, TaskOp::MapF32(_)) {
                    "pass a named function or a lambda capturing only scalar data; pass numeric buffers as messages"
                } else {
                    "pass a named function or a lambda capturing only scalar data; send strings as messages"
                };
                error.get_or_insert_with(|| {
                    Diag::new(
                        job.span,
                        "a task needs an exact function with no managed captures",
                    )
                    .help(help)
                });
            }
            let ret = fns[*id as usize].ret;
            if matches!(op, TaskOp::MapF32(_)) {
                let success = match types.kind(ret) {
                    TyKind::Result(value, err) if matches!(types.kind(*err), TyKind::Str) => *value,
                    _ => ret,
                };
                if !matches!(types.kind(success), TyKind::List(element)
                    if matches!(types.kind(*element), TyKind::Num(Num::F32)))
                {
                    error.get_or_insert_with(|| {
                        Diag::new(job.span, "a numeric worker must return [f32] or [f32]!str")
                    });
                }
            } else if !matches!(
                types.kind(ret),
                TyKind::Str | TyKind::Result(Ty::STR, Ty::STR)
            ) {
                error.get_or_insert_with(|| {
                    Diag::new(job.span, "a worker must return str or str!str")
                });
            }
            work.push((*id, matches!(op, TaskOp::Stream(_))));
        });
    }
    // A helper can be reached from both a database-capable stream and
    // a plain worker. Check both paths, independent of traversal order.
    while let Some((id, stream)) = work.pop() {
        if !seen.insert((id, stream)) {
            continue;
        }
        let f = &fns[id as usize];
        visit_block(&f.body, &mut |node| {
            if error.is_some() {
                return;
            }
            let (where_, reason) = match node {
                Node::Place(p) if matches!(p.root(), Root::Global(_)) => {
                    (f.span, "access a global place")
                }
                Node::Expr(e) => {
                    use TExprKind::*;
                    let reason = match &e.kind {
                        Global(_) => "read a top-level value",
                        CallFn(..) => "call a dynamic function",
                        Call(id, _) | CallClosure(id, ..) => {
                            work.push((*id, stream));
                            return;
                        }
                        Builtin(b, _) => {
                            use crate::tir::Builtin as B;
                            match b {
                                B::Native(idx)
                                    if stream
                                        && bindings[*idx as usize].host
                                        && bindings[*idx as usize]
                                            .symbol
                                            .starts_with("th_host_sql_") =>
                                {
                                    return
                                }
                                B::Native(_) => "call host or native code",
                                B::Task(TaskOp::Line | TaskOp::Stats) if !stream => {
                                    "access a request stream"
                                }
                                B::Task(
                                    TaskOp::Map(_)
                                    | TaskOp::MapF32(_)
                                    | TaskOp::Serve(_)
                                    | TaskOp::Stream(_),
                                ) => "start another worker scope",
                                B::Print | B::ReadFile | B::WriteFile | B::Stdin | B::Args => {
                                    "use process I/O or arguments"
                                }
                                B::Exit | B::Panic => {
                                    "exit or panic (including implicit list unpacking checks)"
                                }
                                _ => {
                                    work.extend(b.lambda().map(|id| (id, stream)));
                                    return;
                                }
                            }
                        }
                        _ => return,
                    };
                    (e.span, reason)
                }
                _ => return,
            };
            error =
                Some(Diag::new(where_, format!("a task cannot {reason}")).help(
                    "keep effects in the owner; use worker-local values and return data or Err",
                ));
        });
    }
    error.map_or(Ok(()), Err)
}
