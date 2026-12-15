//! Keep empty calls out of the inner loop's recursive stack frame.
//! The small entry computes the original prefix, then either returns the
//! accumulator or calls an outlined loop with the current scalar state.
use super::{Fx, Gen};
use crate::tir::{visit_stmt, FnId, Node, TExprKind as E, TPlaceKind, TStmt};
use crate::types::TyKind;
use std::fmt::Write;

impl<'a> Gen<'a> {
    pub(super) fn recursive_loop(&mut self, fx: &mut Fx<'a>, fid: FnId) -> Option<String> {
        let f = fx.f;
        let (last, prefix) = f.body.stmts.split_last()?;
        let TStmt::While(cond, _) = last else {
            return None;
        };
        let E::Truthy(test) = &cond.kind else {
            return None;
        };
        let (E::Local(guard), E::Local(result)) = (&test.kind, &f.body.value.as_ref()?.kind) else {
            return None;
        };
        if f.env.is_some()
            || !fx.inout.is_empty()
            || !fx.moduli.is_empty()
            || self.kind(f.ret) != TyKind::Int
            || f.locals.iter().any(|(_, t)| self.kind(*t) != TyKind::Int)
        {
            return None;
        }

        // These statements have no hidden binders. The parameters and
        // every prefix store cover all state that may reach the loop;
        // other locals keep their ordinary zero initialization. Exclude
        // managed temporaries, globals, aliases and other calls.
        let mut state = f.params.clone();
        let mut valid = true;
        let mut recursive = false;
        let mut nodes = 0;
        for stmt in &f.body.stmts {
            let in_loop = std::ptr::eq(stmt, last);
            visit_stmt(stmt, &mut |n| {
                nodes += 1;
                valid &= match n {
                    Node::Stmt(s) => {
                        matches!(
                            s,
                            TStmt::Assign(..)
                                | TStmt::Compound(..)
                                | TStmt::If(..)
                                | TStmt::Return(Some(_))
                        ) || std::ptr::eq(s, last)
                    }
                    Node::Place(p) => match p.kind {
                        TPlaceKind::Local(l) => {
                            if !in_loop && !state.contains(&l) {
                                state.push(l);
                            }
                            true
                        }
                        _ => false,
                    },
                    Node::Expr(e) => match &e.kind {
                        E::Call(target, _) if in_loop && *target == fid => {
                            recursive = true;
                            true
                        }
                        E::Local(_)
                        | E::Int(_)
                        | E::Bool(_)
                        | E::Unary(..)
                        | E::Binary(..)
                        | E::Truthy(_) => true,
                        _ => false,
                    },
                };
            });
            // Keep the entry cheap to inline and the state small enough for
            // six integer argument registers on x86-64 System V.
            if !valid || state.len() > 6 || nodes > 96 {
                return None;
            }
        }
        if !recursive {
            return None;
        }

        let helper = format!("recursive_loop_{}", f.name);
        let args: Vec<_> = state.iter().map(|&l| fx.lv(l)).collect();
        let params: Vec<_> = state
            .iter()
            .zip(&args)
            .map(|(&l, name)| {
                if f.params.contains(&l) {
                    format!("int64_t {name}")
                } else {
                    format!("int64_t seed{l}")
                }
            })
            .collect();
        let sig = format!("static int64_t {helper}({})", params.join(", "));
        let mut code = format!(
            "{sig} __attribute__((noinline));\n{} {{\n",
            self.signature(f)
        );
        let locals = fx.decls.len();
        self.stmts(fx, prefix);
        for d in &fx.decls {
            writeln!(code, "    {d}").unwrap();
        }
        // The loop guard and result are plain scalar reads. Testing the
        // guard once more on entry to the helper cannot repeat any work
        // with side effects or change which checked operation traps first.
        code += &std::mem::take(&mut fx.out);
        writeln!(
            code,
            "    if (!{}) return {};",
            fx.lv(*guard),
            fx.lv(*result)
        )
        .unwrap();
        writeln!(
            code,
            "    return {helper}({});\n}}\n\n{sig} {{",
            args.join(", ")
        )
        .unwrap();

        fx.decls.truncate(locals);
        for &l in &state[f.params.len()..] {
            fx.line(&format!("{} = seed{l};", fx.lv(l)));
        }
        self.stmt(fx, last);
        fx.line(&format!("return {};", fx.lv(*result)));
        for d in &fx.decls {
            writeln!(code, "    {d}").unwrap();
        }
        code += &fx.out;
        Some(code + "}\n\n")
    }
}
