//! Opt-in, compiler-observed source bindings. This does not resolve names a
//! second time. Keep only the last successful pass of each specialization.
use super::{
    check_c_library_indexed, library_roots, short_name, start_indexed, Cx, FnDef, LocalId, Slot,
    Span, TFn, Ty,
};
use crate::ast::{Program, TypeDefKind};
use crate::diag::{Diag, DiagnosticCode, Source};
use crate::types::{TyKind, TypeTable};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Function,
    Type,
    Variant,
    Parameter,
    Local,
}

impl Form {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Type => "type",
            Self::Variant => "variant",
            Self::Parameter => "parameter",
            Self::Local => "local",
        }
    }
}

pub struct Symbol {
    pub at: Span,
    pub name: String,
    pub form: Form,
    /// Empty for an uninstantiated declaration. Multiple observed
    /// specializations are deliberately not collapsed to one signature.
    pub types: Vec<String>,
}

pub struct Site {
    pub at: Span,
    pub word: String,
    pub definition: Option<Span>,
    pub role: &'static str,
    pub ty: Option<String>,
}

#[derive(Default)]
pub(super) struct Pass {
    locals: BTreeMap<LocalId, (Span, Form)>,
    sites: Vec<RawSite>,
}

pub(super) struct RawSite {
    pub at: Span,
    pub word: String,
    pub definition: Option<Span>,
    pub role: &'static str,
    pub ty: Option<Ty>,
}

#[derive(Default)]
pub struct Resolved {
    pub symbols: Vec<Symbol>,
    pub sites: Vec<Site>,
    pub indirect: usize,
}

impl Cx {
    pub(super) fn binding(&mut self, id: LocalId, at: Span, form: Form) {
        if let Some(pass) = &mut self.trace {
            pass.locals.insert(id, (at, form));
        }
    }

    pub(super) fn site(
        &mut self,
        at: Span,
        word: &str,
        definition: Option<Span>,
        role: &'static str,
        ty: Option<Ty>,
    ) {
        if let Some(pass) = &mut self.trace {
            pass.sites.push(RawSite {
                at,
                word: word.to_owned(),
                definition,
                role,
                ty,
            });
        }
    }

    pub(super) fn local_site(&mut self, id: LocalId, at: Span, role: &'static str) {
        if let Some(pass) = &mut self.trace {
            let (name, ty) = &self.locals[id as usize];
            pass.sites.push(RawSite {
                at,
                word: short_name(name).to_owned(),
                definition: pass.locals.get(&id).map(|&(at, _)| at),
                role,
                ty: Some(*ty),
            })
        }
    }

    pub(super) fn named_site(&mut self, at: Span, def: &FnDef, role: &'static str, ty: Option<Ty>) {
        self.site(at, short_name(&def.name), Some(def.span), role, ty);
    }

    pub(super) fn untracked(&mut self, at: Span, name: &str, reason: &'static str) {
        if self.trace.is_some() {
            self.site(at, short_name(name), None, reason, None);
        }
    }
}

/// Match the compiler roots of the corresponding project command.
pub enum Roots {
    Program,
    SourceLibrary,
    NativeLibrary,
}

/// A failed ordinary check yields no resolved bindings. In particular, do
/// not add library roots to a program: they could infer a field type that the
/// ordinary build cannot infer or introduce a failure in unused code.
pub fn analyze(
    src: &mut Source,
    roots: Roots,
) -> std::result::Result<Resolved, (DiagnosticCode, Diag)> {
    let prog = crate::modules::load(src, true)?;
    analyze_program(&prog, roots).map_err(|error| (DiagnosticCode::Type, error))
}

/// Reserve builtin, layout and contextual names for this conservative
/// textual rename. An ordinary check still decides language legality.
pub fn rename_word(new: &str) -> bool {
    new.len() <= 64
        && new != "_"
        && !matches!(new, "use" | "as" | "no_alloc")
        && !super::BUILTIN_VALUES.contains(&new)
        && !crate::check_builtins::BUILTIN_NAMES.contains(&new)
        && crate::lexer::lex_fragment(new, 0).is_ok_and(|tokens| {
            matches!(tokens.first().map(|t| &t.tok), Some(crate::lexer::Tok::Ident(s)) if s == new)
        })
}
fn analyze_program(prog: &Program, roots: Roots) -> super::Result<Resolved> {
    let (program, facts) = match roots {
        Roots::NativeLibrary => {
            let (library, facts) = check_c_library_indexed(prog, true)?;
            (library.program, facts)
        }
        Roots::Program | Roots::SourceLibrary => {
            let (mut c, main) = start_indexed(prog, crate::Options { v1: true }, true)?;
            if matches!(roots, Roots::SourceLibrary) {
                library_roots(&mut c, prog)?;
            }
            c.solve()?;
            c.finish_indexed(main)?
        }
    };
    let mut facts = facts.expect("index requested");
    let mut signatures = BTreeMap::<u32, Vec<String>>::new();
    for f in &program.fns {
        if f.env.is_some() || f.span == Span::default() {
            continue;
        }
        signatures
            .entry(f.span.lo)
            .or_default()
            .push(signature(f, &program.types));
    }
    for f in &prog.fns {
        facts.symbols.push(Symbol {
            at: f.span,
            name: f.name.clone(),
            form: Form::Function,
            types: signatures.remove(&f.span.lo).unwrap_or_default(),
        });
    }
    for t in &prog.types {
        let types = vec![t.name.clone()];
        facts.symbols.push(Symbol {
            at: t.span,
            name: t.name.clone(),
            form: Form::Type,
            types: types.clone(),
        });
        if let TypeDefKind::Enum(variants) = &t.kind {
            facts.symbols.extend(variants.iter().map(|variant| Symbol {
                at: variant.span,
                name: variant.name.clone(),
                form: Form::Variant,
                types: types.clone(),
            }));
        }
    }
    Ok(facts)
}

fn signature(f: &TFn, t: &TypeTable) -> String {
    let params = f
        .params
        .iter()
        .zip(&f.inout)
        .map(|(&id, &inout)| {
            let arg = t.display(f.locals[id as usize].1);
            if inout {
                format!("&{arg}")
            } else {
                arg
            }
        })
        .collect::<Vec<_>>()
        .join(",");
    format!("({params})->{}", t.display(f.ret))
}

pub(super) fn resolved(slots: &[Slot], fns: &[TFn], t: &mut TypeTable) -> Resolved {
    use crate::tir::{visit_block, Node, TExprKind};
    let mut facts = Resolved::default();
    for (slot, f) in slots.iter().zip(fns) {
        let Some(p) = &slot.trace else { continue };
        for (&id, &(at, form)) in &p.locals {
            let (name, ty) = &f.locals[id as usize];
            facts.symbols.push(Symbol {
                at,
                name: name.clone(),
                form,
                types: vec![t.display(*ty)],
            });
        }
        facts
            .sites
            .extend(p.sites.iter().map(|site| finish_site(site, t)));
        visit_block(&f.body, &mut |node| {
            if let Node::Expr(e) = node {
                facts.indirect += usize::from(matches!(e.kind, TExprKind::CallFn(..)));
            }
        });
    }
    facts
}

pub(super) fn finish_site(site: &RawSite, t: &mut TypeTable) -> Site {
    let ty = site.ty.and_then(|ty| {
        let ty = t.resolve(ty);
        (!matches!(t.kind(ty), TyKind::Var(_)) && t.is_concrete(ty)).then(|| t.display(ty))
    });
    Site {
        at: site.at,
        word: site.word.clone(),
        definition: site.definition,
        role: site.role,
        ty,
    }
}
