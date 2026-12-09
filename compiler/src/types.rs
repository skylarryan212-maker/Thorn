//! Interned types with unification variables.
//!
//! Types are hash-consed into `Ty` handles. Inference variables live in the same table; a variable
//! is either unbound or bound to another type. Numeric variables (the type of an integer literal
//! that has not been used yet) may only become `int` or `float` and default to `int`.

use crate::ast::NodeId;
use crate::diag::Span;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Ty(pub u32);

impl Ty {
    pub const INT: Ty = Ty(0);
    pub const FLOAT: Ty = Ty(1);
    pub const BOOL: Ty = Ty(2);
    pub const STR: Ty = Ty(3);
    pub const UNIT: Ty = Ty(4);
    pub const NEVER: Ty = Ty(5);
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TyKind {
    Int,
    Float,
    Bool,
    Str,
    Unit,
    /// The type of expressions that never produce a value (`panic`, `exit`).
    Never,
    List(Ty),
    Map(Ty, Ty),
    Set(Ty),
    Tuple(Vec<Ty>),
    Record(u32),
    Enum(u32),
    Closure(u32),
    Var(u32),
}

#[derive(Clone, Debug)]
pub struct VarState {
    pub binding: Option<Ty>,
    pub numeric: bool,
}

#[derive(Clone, Debug)]
pub struct RecordDef {
    pub name: String,
    pub fields: Vec<(String, Ty)>,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct VariantDef {
    pub name: String,
    pub fields: Vec<(String, Ty)>,
}

#[derive(Clone, Debug)]
pub struct EnumDef {
    pub name: String,
    pub variants: Vec<VariantDef>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClosureOrigin {
    Lambda(NodeId),
    Func(String),
}

#[derive(Clone, Debug)]
pub struct ClosureDef {
    pub origin: ClosureOrigin,
    pub captures: Vec<(String, Ty)>,
}

#[derive(Default)]
pub struct TypeTable {
    kinds: Vec<TyKind>,
    intern: HashMap<TyKind, Ty>,
    pub vars: Vec<VarState>,
    pub records: Vec<RecordDef>,
    pub enums: Vec<EnumDef>,
    pub closures: Vec<ClosureDef>,
    closure_intern: HashMap<(ClosureOrigin, Vec<Ty>), u32>,
    /// Incremented on every variable binding; used to detect progress between checker passes.
    pub bind_count: u64,
}

pub enum Mismatch {
    Types(Ty, Ty),
    Numeric(Ty),
    Occurs,
}

impl TypeTable {
    pub fn new() -> TypeTable {
        let mut t = TypeTable::default();
        for k in [
            TyKind::Int,
            TyKind::Float,
            TyKind::Bool,
            TyKind::Str,
            TyKind::Unit,
            TyKind::Never,
        ] {
            t.mk(k);
        }
        t
    }

    pub fn mk(&mut self, kind: TyKind) -> Ty {
        if let Some(&t) = self.intern.get(&kind) {
            return t;
        }
        let t = Ty(self.kinds.len() as u32);
        self.kinds.push(kind.clone());
        self.intern.insert(kind, t);
        t
    }

    pub fn kind(&self, t: Ty) -> &TyKind {
        &self.kinds[t.0 as usize]
    }

    pub fn list(&mut self, elem: Ty) -> Ty {
        self.mk(TyKind::List(elem))
    }

    pub fn map(&mut self, k: Ty, v: Ty) -> Ty {
        self.mk(TyKind::Map(k, v))
    }

    pub fn set(&mut self, elem: Ty) -> Ty {
        self.mk(TyKind::Set(elem))
    }

    pub fn tuple(&mut self, items: Vec<Ty>) -> Ty {
        self.mk(TyKind::Tuple(items))
    }

    pub fn fresh_var(&mut self, numeric: bool) -> Ty {
        let id = self.vars.len() as u32;
        self.vars.push(VarState {
            binding: None,
            numeric,
        });
        // Vars are never shared through the intern table, so each one gets its own handle.
        let t = Ty(self.kinds.len() as u32);
        self.kinds.push(TyKind::Var(id));
        t
    }

    pub fn closure(&mut self, origin: ClosureOrigin, captures: Vec<(String, Ty)>) -> Ty {
        let key = (
            origin.clone(),
            captures.iter().map(|c| c.1).collect::<Vec<_>>(),
        );
        let id = match self.closure_intern.get(&key) {
            Some(&id) => id,
            None => {
                let id = self.closures.len() as u32;
                self.closures.push(ClosureDef { origin, captures });
                self.closure_intern.insert(key, id);
                id
            }
        };
        self.mk(TyKind::Closure(id))
    }

    /// Follow variable bindings at the top level only.
    pub fn shallow(&self, mut t: Ty) -> Ty {
        while let TyKind::Var(v) = self.kind(t) {
            match self.vars[*v as usize].binding {
                Some(b) => t = b,
                None => return t,
            }
        }
        t
    }

    pub fn unbound_var(&self, t: Ty) -> Option<u32> {
        match self.kind(self.shallow(t)) {
            TyKind::Var(v) => Some(*v),
            _ => None,
        }
    }

    pub fn is_numeric_var(&self, t: Ty) -> bool {
        self.unbound_var(t)
            .is_some_and(|v| self.vars[v as usize].numeric)
    }

    fn bind(&mut self, v: u32, t: Ty) {
        self.vars[v as usize].binding = Some(t);
        self.bind_count += 1;
    }

    /// Replace every bound variable inside `t` by its binding.
    pub fn resolve(&mut self, t: Ty) -> Ty {
        let t = self.shallow(t);
        let kind = self.kind(t).clone();
        let rebuilt = match kind {
            TyKind::List(e) => TyKind::List(self.resolve(e)),
            TyKind::Map(k, v) => TyKind::Map(self.resolve(k), self.resolve(v)),
            TyKind::Set(e) => TyKind::Set(self.resolve(e)),
            TyKind::Tuple(items) => {
                TyKind::Tuple(items.into_iter().map(|i| self.resolve(i)).collect())
            }
            _ => return t,
        };
        self.mk(rebuilt)
    }

    /// True when `t` contains no unbound variables.
    pub fn is_concrete(&self, t: Ty) -> bool {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Var(_) => false,
            TyKind::List(e) | TyKind::Set(e) => self.is_concrete(*e),
            TyKind::Map(k, v) => self.is_concrete(*k) && self.is_concrete(*v),
            TyKind::Tuple(items) => items.iter().all(|&i| self.is_concrete(i)),
            _ => true,
        }
    }

    /// Bind every unbound numeric variable inside `t` to `int`.
    pub fn default_numeric(&mut self, t: Ty) {
        let t = self.shallow(t);
        match self.kind(t).clone() {
            TyKind::Var(v) if self.vars[v as usize].numeric => self.bind(v, Ty::INT),
            TyKind::List(e) | TyKind::Set(e) => self.default_numeric(e),
            TyKind::Map(k, v) => {
                self.default_numeric(k);
                self.default_numeric(v);
            }
            TyKind::Tuple(items) => items.into_iter().for_each(|i| self.default_numeric(i)),
            _ => {}
        }
    }

    fn occurs(&self, v: u32, t: Ty) -> bool {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Var(w) => *w == v,
            TyKind::List(e) | TyKind::Set(e) => self.occurs(v, *e),
            TyKind::Map(k, x) => self.occurs(v, *k) || self.occurs(v, *x),
            TyKind::Tuple(items) => items.iter().any(|&i| self.occurs(v, i)),
            _ => false,
        }
    }

    pub fn unify(&mut self, a: Ty, b: Ty) -> Result<(), Mismatch> {
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return Ok(());
        }
        match (self.kind(a).clone(), self.kind(b).clone()) {
            (TyKind::Never, _) | (_, TyKind::Never) => Ok(()),
            (TyKind::Var(v), TyKind::Var(w)) => {
                let numeric = self.vars[v as usize].numeric || self.vars[w as usize].numeric;
                self.vars[w as usize].numeric = numeric;
                self.bind(v, b);
                Ok(())
            }
            (TyKind::Var(v), other) | (other, TyKind::Var(v)) => {
                let target = if matches!(self.kind(a), TyKind::Var(_)) {
                    b
                } else {
                    a
                };
                if self.vars[v as usize].numeric && !matches!(other, TyKind::Int | TyKind::Float) {
                    return Err(Mismatch::Numeric(target));
                }
                if self.occurs(v, target) {
                    return Err(Mismatch::Occurs);
                }
                self.bind(v, target);
                Ok(())
            }
            (TyKind::List(x), TyKind::List(y)) | (TyKind::Set(x), TyKind::Set(y)) => {
                self.unify(x, y)
            }
            (TyKind::Map(k1, v1), TyKind::Map(k2, v2)) => {
                self.unify(k1, k2)?;
                self.unify(v1, v2)
            }
            (TyKind::Tuple(xs), TyKind::Tuple(ys)) if xs.len() == ys.len() => {
                for (x, y) in xs.into_iter().zip(ys) {
                    self.unify(x, y)?;
                }
                Ok(())
            }
            _ => Err(Mismatch::Types(a, b)),
        }
    }

    /// User-facing spelling of a type, matching the annotation syntax.
    pub fn display(&self, t: Ty) -> String {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Int => "int".into(),
            TyKind::Float => "float".into(),
            TyKind::Bool => "bool".into(),
            TyKind::Str => "str".into(),
            TyKind::Unit => "nothing".into(),
            TyKind::Never => "never".into(),
            TyKind::List(e) => format!("[{}]", self.display(*e)),
            TyKind::Map(k, v) => format!("{{{}:{}}}", self.display(*k), self.display(*v)),
            TyKind::Set(e) => format!("{{{}}}", self.display(*e)),
            TyKind::Tuple(items) => format!(
                "({})",
                items
                    .iter()
                    .map(|&i| self.display(i))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            TyKind::Record(r) => self.records[*r as usize].name.clone(),
            TyKind::Enum(e) => self.enums[*e as usize].name.clone(),
            TyKind::Closure(_) => "function".into(),
            TyKind::Var(v) if self.vars[*v as usize].numeric => "number".into(),
            TyKind::Var(_) => "?".into(),
        }
    }

    // ---------------------------------------------------------------- capabilities

    pub fn supports_eq(&self, t: Ty) -> bool {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Closure(_) | TyKind::Var(_) => false,
            TyKind::List(e) | TyKind::Set(e) => self.supports_eq(*e),
            TyKind::Map(k, v) => self.supports_eq(*k) && self.supports_eq(*v),
            TyKind::Tuple(items) => items.iter().all(|&i| self.supports_eq(i)),
            TyKind::Record(r) => self.records[*r as usize]
                .fields
                .iter()
                .all(|f| self.supports_eq(f.1)),
            TyKind::Enum(e) => self.enums[*e as usize]
                .variants
                .iter()
                .all(|v| v.fields.iter().all(|f| self.supports_eq(f.1))),
            _ => true,
        }
    }

    pub fn supports_hash(&self, t: Ty) -> bool {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Map(..) | TyKind::Set(_) => false,
            TyKind::List(e) => self.supports_hash(*e),
            TyKind::Tuple(items) => items.iter().all(|&i| self.supports_hash(i)),
            _ => self.supports_eq(t),
        }
    }

    pub fn supports_ord(&self, t: Ty) -> bool {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Int | TyKind::Float | TyKind::Str | TyKind::Bool => true,
            TyKind::List(e) => self.supports_ord(*e),
            TyKind::Tuple(items) => items.iter().all(|&i| self.supports_ord(i)),
            _ => false,
        }
    }

    /// Whether values of this type own heap memory (and so need reference counting).
    pub fn is_managed(&self, t: Ty) -> bool {
        let t = self.shallow(t);
        match self.kind(t) {
            TyKind::Int
            | TyKind::Float
            | TyKind::Bool
            | TyKind::Unit
            | TyKind::Never
            | TyKind::Var(_) => false,
            TyKind::Str | TyKind::List(_) | TyKind::Map(..) | TyKind::Set(_) | TyKind::Enum(_) => {
                true
            }
            TyKind::Tuple(items) => items.iter().any(|&i| self.is_managed(i)),
            TyKind::Record(r) => self.records[*r as usize]
                .fields
                .iter()
                .any(|f| self.is_managed(f.1)),
            TyKind::Closure(c) => self.closures[*c as usize]
                .captures
                .iter()
                .any(|f| self.is_managed(f.1)),
        }
    }

    pub fn count(&self) -> usize {
        self.kinds.len()
    }
}
