//! Intern words once when a closed string-to-int index is built in one
//! pass and immediately read in another. Keep both loops: moving the reads
//! into the first loop could reorder effects or hide a checked failure.
//!
//! ```text
//! for w in [optional_header] + text.split:
//!         if w !in ids: ids[w] = names.len; names.push(w); ...
//! [one scalar lookup of the header]
//! for w in text.split: ... ids[w] ...
//! ```
//!
//! Neither the names nor the number or shape of consumers is fixed.
use super::{pat_binds, split_prefix, Fx, Gen};
use crate::ast::BinOp;
use crate::tir::*;
use crate::types::{Ty, TyKind};
use std::collections::HashSet;
use TExprKind as E;
use TPlaceKind as P;

#[derive(Clone, Copy)]
pub(super) struct Plan<'a> {
    pub map: LocalId,
    first: &'a TStmt,
    second: &'a TStmt,
    head: Option<LocalId>,
    text: LocalId,
    word: LocalId,
    init: &'a TExpr,
    on_insert: &'a [TStmt],
    consume: &'a [TStmt],
}

fn local(e: &TExpr) -> Option<LocalId> {
    if let E::Local(id) = e.kind {
        Some(id)
    } else {
        None
    }
}

fn words(e: &TExpr) -> Option<LocalId> {
    let E::Builtin(Builtin::Split, args) = &e.kind else {
        return None;
    };
    let [s] = args.as_slice() else { return None };
    local(s)
}

// Nothing can rebind the word, prefix or source in the registration body.
// Permit appending values to local lists and advancing a checked counter.
fn insertion(s: &TStmt) -> bool {
    match s {
        TStmt::Expr(TExpr {
            kind:
                E::BuiltinMut(
                    Builtin::Push,
                    TPlace {
                        kind: P::Local(_), ..
                    },
                    args,
                ),
            ..
        }) => {
            matches!(args.as_slice(),[e] if matches!(e.kind,E::Local(_) | E::Int(_) | E::Str(_) | E::Bool(_)) || matches!(&e.kind,E::List(a) if a.is_empty()))
        }
        TStmt::Compound(
            TPlace {
                kind: P::Local(_),
                ty,
                ..
            },
            BinOp::Add | BinOp::Sub,
            v,
        ) => *ty == Ty::INT && matches!(v.kind, E::Int(_)),
        _ => false,
    }
}

// The registration loop already left the word bound to the last token
// (or its prior value on an empty split). The second loop has the same
// binder, no early exits and no observation of that binder except ids[w].
fn replay(body: &TBlock, map: LocalId, word: LocalId) -> bool {
    let (mut reads, mut allowed, mut ok) = (0, 0, body.value.is_none());
    visit_block(body, &mut |node| match node {
        Node::Expr(x) => match &x.kind {
            E::Local(id) if *id == word => reads += 1,
            E::Index(m, k) if local(m) == Some(map) && local(k) == Some(word) => allowed += 1,
            E::If(..) | E::Match(..) | E::Try(..) | E::OrElse(..) | E::Recover(..) | E::Ref(..) => {
                ok = false
            }
            _ => {}
        },
        Node::Place(p) if matches!(p.kind,P::Local(id) if id==word) => ok = false,
        Node::Stmt(s)
            if !matches!(s, TStmt::Expr(..) | TStmt::Assign(..) | TStmt::Compound(..)) =>
        {
            ok = false
        }
        _ => {}
    });
    ok && allowed != 0 && allowed == reads
}

fn pair<'a>(g: &Gen<'_>, ss: &'a [TStmt]) -> Option<Plan<'a>> {
    let (first, rest) = ss.split_first()?;
    let TStmt::For(
        TFor::List {
            vars: ForVars::One(w),
            list,
        },
        body,
    ) = first
    else {
        return None;
    };
    let (head, text) = if let E::Binary(BinOp::Add, a, b) = &list.kind {
        let E::List(xs) = &a.kind else { return None };
        let [x] = xs.as_slice() else { return None };
        (Some(local(x)?), words(b)?)
    } else {
        (None, words(list)?)
    };
    if text == *w || head == Some(*w) || body.value.is_some() {
        return None;
    }
    let [TStmt::If(arms, None)] = body.stmts.as_slice() else {
        return None;
    };
    let [(guard, fresh)] = arms.as_slice() else {
        return None;
    };
    let E::Binary(BinOp::NotIn, key, m) = &guard.kind else {
        return None;
    };
    let map = local(m)?;
    let TyKind::Map(k, v) = g.kind(m.ty) else {
        return None;
    };
    if g.kind(k) != TyKind::Str
        || g.kind(v) != TyKind::Int
        || local(key) != Some(*w)
        || fresh.value.is_some()
    {
        return None;
    }
    let [TStmt::Assign(dest, init), on_insert @ ..] = fresh.stmts.as_slice() else {
        return None;
    };
    let P::Index(base, index) = &dest.kind else {
        return None;
    };
    // The candidate ID is evaluated even on a hit or at end of input.
    // Only allow pure, total leaf reads that cannot depend on w.
    if !matches!(base.kind,P::Local(id) if id==map)
        || local(index) != Some(*w)
        || !(matches!(init.kind, E::Int(_) | E::Local(_))
            || matches!(&init.kind,E::Builtin(Builtin::Len,args)
            if matches!(args.as_slice(),[a] if local(a).is_some() && matches!(g.kind(a.ty),TyKind::List(_)))))
        || !on_insert.iter().all(insertion)
    {
        return None;
    }
    let second = match rest {
        [TStmt::Assign(
            TPlace {
                kind: P::Local(_), ..
            },
            TExpr {
                kind: E::Index(base, k),
                ..
            },
        ), second, ..]
            if head.is_some() && local(base) == Some(map) && local(k) == head =>
        {
            second
        }
        [second, ..] => second,
        _ => return None,
    };
    let TStmt::For(
        TFor::List {
            vars: ForVars::One(w2),
            list,
        },
        body,
    ) = second
    else {
        return None;
    };
    if w != w2 || words(list) != Some(text) || !replay(body, map, *w) {
        return None;
    }
    Some(Plan {
        map,
        first,
        second,
        head,
        text,
        word: *w,
        init,
        on_insert,
        consume: &body.stmts,
    })
}

// Every occurrence of the map must be accounted for, including place
// bases, captures and assignments hidden under alternate control flow.
fn closed(f: &TFn, q: Plan<'_>) -> bool {
    let m = q.map;
    // The tested membership and insertion are known; count one
    // top-level empty initialization and any number of point reads.
    let (mut all, mut allowed, mut resets, mut bad) = (0, 2, 0, false);
    let mut binds = HashSet::new();
    visit_block(&f.body, &mut |node| match node {
        Node::Place(p) if matches!(p.kind,P::Local(id) if id==m) => all += 1,
        Node::Expr(x) if local(x) == Some(m) => all += 1,
        Node::Stmt(TStmt::Assign(p, v))
            if matches!(p.kind,P::Local(id) if id==m)
                && matches!(&v.kind,E::Map(items) if items.is_empty()) =>
        {
            bad |= !f
                .body
                .stmts
                .iter()
                .any(|s| matches!(s,TStmt::Assign(dst,_) if std::ptr::eq(dst,p)));
            resets += 1;
            allowed += 1
        }
        Node::Expr(TExpr {
            kind: E::Index(base, k),
            ..
        }) if local(base) == Some(m) && matches!(k.kind, E::Local(_) | E::Str(_)) => allowed += 1,
        Node::Stmt(TStmt::For(h, _)) => bad |= split_prefix::for_assigns(h, m),
        Node::Stmt(TStmt::Match(_, arms))
        | Node::Expr(TExpr {
            kind: E::Match(_, arms),
            ..
        }) => {
            for arm in arms {
                pat_binds(&arm.pat, &mut binds);
            }
        }
        Node::Expr(TExpr {
            kind: E::Recover(_) | E::Try(_) | E::OrElse(..),
            ..
        }) => bad = true,
        _ => {}
    });
    !bad && !binds.contains(&m) && all == allowed && resets == 1
}

pub(super) fn prove<'a>(g: &Gen<'_>, f: &'a TFn) -> Option<Plan<'a>> {
    if !g.private_strings || !f.params.is_empty() || f.env.is_some() || f.body.stmts.len() > 1024 {
        return None;
    }
    let blocks = std::iter::once(&f.body).chain(f.body.stmts.iter().filter_map(|s| match s {
        TStmt::For(_, b) | TStmt::While(_, b) => Some(b),
        _ => None,
    }));
    for b in blocks {
        for i in 0..b.stmts.len() {
            if let Some(p) = pair(g, &b.stmts[i..]) {
                return closed(f, p).then_some(p);
            }
        }
    }
    None
}

impl<'a> Gen<'a> {
    pub(super) fn symbol_loop(&mut self, fx: &mut Fx<'a>, s: &'a TStmt) -> bool {
        let Some(q) = fx.symbols else { return false };
        let m = fx.lv(q.map);
        if std::ptr::eq(s, q.first) {
            let head = q.head.map(|x| fx.lv(x)).unwrap_or_else(|| "NULL".into());
            let src = fx.lv(q.text);
            fx.line(&format!("{{ /* closed word registration */ {m}.used = 0;"));
            fx.indent += 1;
            fx.line(&format!(
                "int64_t cursor = {};",
                if q.head.is_some() { -1 } else { 0 }
            ));
            fx.line("for (;;) {");
            fx.indent += 1;
            fx.line("bool fresh;");
            let init = self.expr(fx, q.init);
            fx.line(&format!(
                "RtSymbol *item = rt_symbols_next(&{m}, &cursor, {head}, {src}, {}, &fresh);",
                init.c
            ));
            fx.line("if (!item) break;");
            self.assign_local(fx, q.word, "item->key", Ty::STR);
            fx.line("if (fresh) {");
            fx.indent += 1;
            self.stmts(fx, q.on_insert);
            fx.indent -= 1;
            fx.line("}");
            fx.indent -= 1;
            fx.line("}");
            fx.indent -= 1;
            fx.line("}");
        } else if std::ptr::eq(s, q.second) {
            let i = fx.tmp_plain("int64_t".into());
            fx.line(&format!("for ({i} = 0; {i} < {m}.used; ++{i}) {{"));
            fx.indent += 1;
            fx.symbol_read = Some((q.word, format!("{m}.ids[{i}]")));
            self.stmts(fx, q.consume);
            fx.symbol_read = None;
            fx.indent -= 1;
            fx.line("}");
        } else {
            return false;
        }
        true
    }
}
