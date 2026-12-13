//! The first bare-metal ABI is a bounded scalar state transition, not a
//! freestanding version of the desktop runtime. A board adapter supplies the
//! samples and deals with faults. This module checks *before* C generation.
use crate::ast::{BinOp, TypeExpr};
use crate::diag::{Diag, Result, Source, Span};
use crate::tir::{visit_block, Node, TExprKind as E, TPlaceKind, TStmt};
use crate::types::Ty;

fn is_int(ty: Option<&TypeExpr>) -> bool {
    matches!(ty, Some(TypeExpr::Named(n, _)) if n == "int")
}

fn supported(op: BinOp) -> bool {
    use BinOp::*;
    matches!(
        op,
        Add | Sub | Mul | Mod | FloorDiv | Eq | Ne | Lt | Gt | Le | Ge
    )
}

fn lower(source: &Source) -> Result<String> {
    let program = crate::parser::parse(&source.main().text, true)?;
    let bad_entry = || {
        Diag::new(
            Span::new(0, 0),
            "rv64im expects only one function: no_alloc step(sample:int,state:int):int=...",
        )
        .help("omit imports, types, other functions and top-level statements")
    };
    let [entry] = program.fns.as_slice() else {
        return Err(bad_entry());
    };
    if !program.uses.is_empty()
        || !program.types.is_empty()
        || !program.main.stmts.is_empty()
        || !entry.no_alloc
        || entry.name != "step"
        || !is_int(entry.ret.as_ref())
        || entry.params.len() != 2
        || entry
            .params
            .iter()
            .any(|p| p.inout || !is_int(p.ty.as_ref()))
    {
        return Err(bad_entry());
    }
    let (p, id) = crate::check::check_step(&program, entry.span)?;
    let f = &p.fns[id as usize];
    let mut bad = None;
    let mut nodes = 0;
    visit_block(&f.body, &mut |node| {
        nodes += 1;
        let ok = match node {
            Node::Expr(e) if matches!(e.ty, Ty::INT | Ty::BOOL) => match &e.kind {
                E::Int(_)
                | E::Bool(_)
                | E::Local(_)
                | E::Unary(..)
                | E::Truthy(_)
                | E::And(..)
                | E::Or(..)
                | E::Cond(..)
                | E::If(..) => true,
                E::Binary(op, ..) => supported(*op),
                _ => false,
            },
            Node::Stmt(
                TStmt::Assign(..) | TStmt::Expr(_) | TStmt::If(..) | TStmt::Return(Some(_)),
            ) => true,
            Node::Stmt(TStmt::Compound(_, op, _)) => supported(*op),
            Node::Place(place) => matches!(place.kind, TPlaceKind::Local(_)),
            _ => false,
        };
        if !ok && bad.is_none() {
            bad = Some(match node {
                Node::Expr(e) => e.span,
                _ => f.span,
            });
        }
    });
    if let Some(span) = bad {
        return Err(Diag::new(span, "unsupported rv64im operation")
            .help("use checked int arithmetic, bool, locals, if and return; no calls or loops"));
    }
    if nodes > 512 || f.locals.len() > 32 {
        return Err(Diag::new(
            f.span,
            "rv64im step exceeds 512 IR nodes or 32 locals",
        ));
    }
    Ok(crate::codegen::emit_program(p, source, Some(id)))
}

pub fn emit(source: &Source) -> std::result::Result<String, String> {
    lower(source).map_err(|d| source.render(&d))
}
