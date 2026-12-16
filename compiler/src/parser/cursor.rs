//! First-class file-scoped v1 cursor syntax. Lower directly to ordinary
//! checked Thorn AST nodes, without changing text, cache, runtime or codegen.
use super::{shifted, Parser};
use crate::ast::{
    BinOp, Block, Expr, ExprKind, Param, Program, Stmt, StmtKind, TypeDefKind, TypeExpr, UnOp,
};
use crate::diag::{Diag, Result, Span};
use crate::lexer::Tok;
use std::collections::HashSet;
use std::rc::Rc;

const FIELDS: [(&str, &str); 5] = [
    ("pos", "at"),
    ("error", "err"),
    ("v1mode", "v1"),
    ("inputs", "t"),
    ("events", "out"),
];
const ROLES: [&str; 5] = ["peek", "raw", "take", "expect", "emit"];
const ARITY: [usize; 5] = [1, 1, 1, 2, 3];

pub(super) struct Cursor {
    receiver: String,
    state: String,
    state_span: Span,
    adapters: [(String, Span); 5],
    rules: HashSet<String>,
}

fn word(t: &Tok, value: &str) -> bool {
    matches!(t, Tok::Ident(s) if s == value)
}

fn field(name: &str) -> Option<&'static str> {
    FIELDS.iter().find_map(|(a, f)| (*a == name).then_some(*f))
}

fn reserved(name: &str) -> bool {
    field(name).is_some()
        || ROLES.contains(&name)
        || matches!(name, "_" | "step" | "bail" | "on" | "otherwise")
}

fn named(ty: Option<&TypeExpr>, expected: &str) -> bool {
    matches!(ty, Some(TypeExpr::Named(name, _)) if name == expected)
}

impl Cursor {
    /// Check the written contract even when no rule is called.
    pub(super) fn validate(&self, program: &Program) -> Result<()> {
        let mut states = program.types.iter().filter(|t| t.name == self.state);
        let state = states
            .next()
            .filter(|_| states.next().is_none())
            .ok_or_else(|| {
                Diag::new(
                    self.state_span,
                    "a parser cursor must name one record defined in this file",
                )
            })?;
        let TypeDefKind::Record(fields) = &state.kind else {
            return Err(Diag::new(
                self.state_span,
                "a parser cursor must be a record",
            ));
        };
        for (_, name) in FIELDS {
            let Some(f) = fields.iter().find(|f| f.name == name) else {
                return Err(Diag::new(
                    self.state_span,
                    format!("parser cursor needs the field {name}"),
                ));
            };
            let (expected, ok) = match name {
                "v1" => ("bool", named(f.ty.as_ref(), "bool")),
                "at" | "err" => ("int", named(f.ty.as_ref(), "int")),
                _ => (
                    "[int]",
                    matches!(f.ty.as_ref(), Some(TypeExpr::List(el)) if named(Some(el), "int")),
                ),
            };
            if !ok {
                return Err(Diag::new(
                    f.span,
                    format!("parser cursor field {name} must be {expected}"),
                ));
            }
        }
        for (i, (name, span)) in self.adapters.iter().enumerate() {
            let mut found = program.fns.iter().filter(|f| f.name == *name);
            let f = found
                .next()
                .filter(|_| found.next().is_none())
                .ok_or_else(|| {
                    Diag::new(
                        *span,
                        format!("the {} adapter must be defined once in this file", ROLES[i]),
                    )
                })?;
            let [receiver, rest @ ..] = &f.params[..] else {
                return Err(Diag::new(
                    *span,
                    "a parser adapter needs a cursor parameter",
                ));
            };
            if !named(receiver.ty.as_ref(), &self.state)
                || receiver.inout != (i >= 2)
                || rest.len() != ARITY[i]
                || rest.iter().any(|p| p.inout || !named(p.ty.as_ref(), "int"))
            {
                return Err(Diag::new(
                    *span,
                    format!(
                        "{} adapter needs {}{} followed by {} integer argument(s)",
                        ROLES[i],
                        if i >= 2 { "&" } else { "" },
                        self.state,
                        ARITY[i],
                    ),
                ));
            }
            if i < 3 {
                let ret = if i == 2 { "bool" } else { "int" };
                if !named(f.ret.as_ref(), ret) {
                    return Err(Diag::new(
                        *span,
                        format!("the {} adapter needs an explicit {ret} result", ROLES[i]),
                    ));
                }
            }
        }
        Ok(())
    }
}

impl Parser<'_, '_> {
    pub(super) fn cursor_header(&mut self) -> Result<()> {
        // Existing uses of the identifier parser are not keywords.
        if !word(self.peek(), "parser")
            || !matches!(self.peek_at(1), Tok::Ident(_))
            || self.peek_at(2) != &Tok::Colon
        {
            return Ok(());
        }
        if !self.v1 {
            return Err(Diag::new(
                self.span(),
                "parser cursor notation requires Thorn v1 (compile with --v1)",
            ));
        }
        self.bump();
        let (receiver, span) = self.ident("a parser cursor name")?;
        if reserved(&receiver) || receiver.starts_with(|c: char| c.is_ascii_uppercase()) {
            return Err(Diag::new(span, "invalid parser cursor variable name"));
        }
        self.expect(&Tok::Colon, "colon before the cursor record type")?;
        let (state, state_span) = self.ident("the parser cursor record type")?;
        if !word(self.peek(), "via") {
            return Err(self.unexpected("via before the five parser adapters"));
        }
        self.bump();
        let mut adapters = Vec::with_capacity(ROLES.len());
        let mut used = HashSet::new();
        for (i, role) in ROLES.iter().enumerate() {
            if i != 0 {
                self.expect(&Tok::Comma, "comma between parser adapters")?;
            }
            let (name, span) = self.ident(&format!("a {role} adapter name"))?;
            if name == receiver || !used.insert(name.clone()) {
                return Err(Diag::new(
                    span,
                    "parser adapters must be distinct functions",
                ));
            }
            adapters.push((name, span));
        }
        self.end_of_line()?;

        // Find top-level heads before bodies so forward rule calls work.
        let mut rules = HashSet::new();
        let mut nesting = 0usize;
        let mut first = true;
        for (i, t) in self.toks.iter().enumerate().skip(self.pos) {
            match t.tok {
                Tok::Indent => {
                    nesting += 1;
                    continue;
                }
                Tok::Dedent => {
                    nesting = nesting.saturating_sub(1);
                    continue;
                }
                Tok::Newline => {
                    first = true;
                    continue;
                }
                _ => {}
            }
            if first && nesting == 0 && word(&t.tok, "rule") {
                if let Some((next, open)) = self.toks.get(i + 1).zip(self.toks.get(i + 2)) {
                    if let (Tok::Ident(name), Tok::LParen) = (&next.tok, &open.tok) {
                        let span = shifted(next.span, self.token_base);
                        if reserved(name) || name == &receiver || used.contains(name) {
                            return Err(Diag::new(
                                span,
                                "parser rule name conflicts with its cursor",
                            ));
                        }
                        if !rules.insert(name.clone()) {
                            return Err(Diag::new(span, "duplicate parser rule"));
                        }
                    }
                }
            }
            first = false;
        }
        if rules.is_empty() {
            return Err(Diag::new(
                state_span,
                "a parser directive needs at least one rule",
            ));
        }
        self.cursor = Some(Rc::new(Cursor {
            receiver,
            state,
            state_span,
            adapters: adapters.try_into().expect("five parser adapters"),
            rules,
        }));
        Ok(())
    }

    pub(super) fn rule_head(&self) -> bool {
        word(self.peek(), "rule")
            && matches!(self.peek_at(1), Tok::Ident(_))
            && self.peek_at(2) == &Tok::LParen
    }

    pub(super) fn rule_param(&self, span: Span) -> Param {
        let cursor = self.cursor.as_ref().expect("checked parser directive");
        Param {
            name: cursor.receiver.clone(),
            ty: Some(TypeExpr::Named(cursor.state.clone(), cursor.state_span)),
            span: Span {
                lo: span.lo,
                hi: span.lo,
            },
            inout: true,
        }
    }

    pub(super) fn cursor_binding(&self, name: &str, span: Span) -> Result<()> {
        // For/binding positions may use _ as an ordinary discard.
        if self.in_rule && name != "_" {
            let cursor = self.cursor.as_ref().expect("active cursor rule");
            if reserved(name) || name == cursor.receiver || cursor.rules.contains(name) {
                return Err(Diag::new(
                    span,
                    format!("{name} cannot shadow a parser cursor name inside a rule"),
                ));
            }
        }
        Ok(())
    }

    fn cursor_place(&mut self, span: Span) -> Expr {
        let cursor = self.cursor.as_ref().expect("active cursor rule");
        // The implicit receiver has no written occurrence at the use site.
        self.mk(
            Span {
                lo: span.lo,
                hi: span.lo,
            },
            ExprKind::Name(cursor.receiver.clone()),
        )
    }

    fn cursor_field(&mut self, name: &str, span: Span) -> Expr {
        let recv = self.cursor_place(span);
        self.mk(
            span,
            ExprKind::Method {
                recv: Box::new(recv),
                name: name.into(),
                name_span: span,
                args: None,
            },
        )
    }

    fn cursor_call(
        &mut self,
        name: String,
        name_span: Span,
        mut args: Vec<Expr>,
        inout: bool,
        span: Span,
    ) -> Expr {
        let mut recv = self.cursor_place(span);
        if inout {
            recv = self.mk(recv.span, ExprKind::Ref(Box::new(recv)));
        }
        args.insert(0, recv);
        self.mk(
            span,
            ExprKind::FileCall {
                name,
                name_span,
                args,
            },
        )
    }

    pub(super) fn cursor_name(&mut self, name: &str, span: Span) -> Result<Option<Expr>> {
        if !self.in_rule {
            return Ok(None);
        }
        if let Some(field) = field(name) {
            return Ok(Some(self.cursor_field(field, span)));
        }
        if let Some(i) = ROLES.iter().position(|&r| r == name) {
            let (adapter, written) = self.cursor.as_ref().unwrap().adapters[i].clone();
            let (args, end) = if self.peek() == &Tok::LParen {
                (self.args()?, self.prev_span())
            } else if i < 2 {
                (vec![self.mk(span, ExprKind::Int(0))], span)
            } else {
                return Err(Diag::new(span, format!("{name} needs parentheses")));
            };
            if args.len() != ARITY[i] {
                return Err(Diag::new(
                    span.to(end),
                    format!("{name} needs {} explicit argument(s)", ARITY[i]),
                ));
            }
            return Ok(Some(self.cursor_call(
                adapter,
                written,
                args,
                i >= 2,
                span.to(end),
            )));
        }
        if self.cursor.as_ref().unwrap().rules.contains(name) {
            if self.peek() != &Tok::LParen {
                return Err(Diag::new(span, "a parser rule call needs parentheses"));
            }
            let args = self.args()?;
            let end = self.prev_span();
            return Ok(Some(self.cursor_call(
                name.into(),
                span,
                args,
                true,
                span.to(end),
            )));
        }
        if reserved(name) {
            return Err(Diag::new(
                span,
                format!("{name} is only a statement or conditional arm inside a parser rule"),
            ));
        }
        Ok(None)
    }

    pub(super) fn cursor_arm(&self, name: &str) -> bool {
        self.in_rule && word(self.peek(), name)
    }

    pub(super) fn cursor_test(&mut self) -> Result<Expr> {
        let start = self.bump().span;
        let tag = self.expr()?;
        let int = matches!(tag.kind, ExprKind::Int(_))
            || matches!(&tag.kind, ExprKind::Unary(UnOp::Neg, e) if matches!(e.kind, ExprKind::Int(_)));
        if !int {
            return Err(Diag::new(
                tag.span,
                "a parser token arm needs an integer tag",
            ));
        }
        let (adapter, written) = self.cursor.as_ref().unwrap().adapters[2].clone();
        let span = start.to(tag.span);
        Ok(self.cursor_call(adapter, written, vec![tag], true, span))
    }

    pub(super) fn cursor_simple(&mut self) -> Option<Stmt> {
        if self.cursor_arm("step") {
            let span = self.bump().span;
            let target = self.cursor_field("at", span);
            let value = self.mk(span, ExprKind::Int(1));
            return Some(Stmt {
                span,
                kind: StmtKind::Assign {
                    target,
                    op: Some(BinOp::Add),
                    value,
                },
            });
        }
        if self.cursor_arm("bail") {
            let span = self.bump().span;
            let error = self.cursor_field("err", span);
            let zero = self.mk(span, ExprKind::Int(0));
            let pred = self.mk(
                span,
                ExprKind::Binary(BinOp::Ne, Box::new(error), Box::new(zero)),
            );
            let body = Block {
                stmts: vec![Stmt {
                    span,
                    kind: StmtKind::Return(None),
                }],
            };
            let guard = self.mk(
                span,
                ExprKind::If {
                    arms: vec![(pred, body)],
                    els: None,
                },
            );
            return Some(Stmt {
                span,
                kind: StmtKind::Expr(guard),
            });
        }
        None
    }
}
