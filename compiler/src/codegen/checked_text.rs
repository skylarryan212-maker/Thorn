//! Short-lived text reads and assembly. Keep all accesses checked, preserve
//! left-to-right evaluation, and never expose a borrowed result to user code.
use super::{
    ascii_masks, c_escape, BinOp, Builtin, Fx, Gen, TExpr, TExprKind as E, TInterp, Ty, TyKind, Val,
};

impl<'a> Gen<'a> {
    /// The caller evaluated and stabilized all fields in source order. The
    /// precomputed, overflow-checked sum bounds each copy, including embedded
    /// NULs. The fresh allocation cannot overlap any of the held strings.
    pub(super) fn fill_text(
        fx: &mut Fx<'a>,
        sb: &str,
        parts: &[TInterp],
        total: &str,
        held: Vec<Val>,
    ) {
        fx.line("{ /* exact text interpolation */");
        fx.indent += 1;
        fx.line(&format!("Str dst = str_alloc({total});"));
        fx.line("char *at = dst->data;");
        let mut fields = held.into_iter();
        for p in parts {
            match p {
                TInterp::Lit(s) => fx.line(&format!(
                    "memcpy(at, \"{}\", {1}); at += {1};",
                    c_escape(s),
                    s.len()
                )),
                TInterp::Val(..) => {
                    let x = fields.next().unwrap().c;
                    fx.line(&format!("if ({x}) {{ int64_t n = {x}->len; if (n == 1) *at = {x}->data[0]; else memcpy(at, {x}->data, (size_t)n); at += n; }}"));
                }
            }
        }
        fx.line(&format!("*at = 0; dst->len = dst->cap; *{sb} = dst;"));
        fx.indent -= 1;
        fx.line("}");
    }

    /// A character slice in a versioned string scan. Byte positions equal
    /// code-point positions only for known ASCII. Keep the original clipping
    /// and the original Unicode path, and return an owned or immortal value.
    pub(super) fn ensure_ascii_slice(&mut self) {
        if self.lazy_done.insert("ascii_slice".into()) {
            self.helpers += r#"
static inline Str rt_ascii_piece(Str s, int64_t lo, int64_t hi) {
    int64_t a, b;
    slice_bounds(s->len, true, lo, true, hi, &a, &b);
    if (b - a == 1) return str_char((unsigned char)s->data[a]);
    if (a == 0 && b == s->len) return retain_str(s);
    return rt_piece(s, s->data + a, b - a);
}
"#;
        }
    }

    /// A list accessor with a literal default, used directly in a test with
    /// another literal. Evaluate the index once before reading the global.
    /// The result never crosses a statement or a call that could replace its
    /// owner: emit the test now and return only its Boolean.
    pub(super) fn text_predicate(
        &mut self,
        fx: &mut Fx<'a>,
        op: BinOp,
        a: &'a TExpr,
        b: &'a TExpr,
    ) -> Option<Val> {
        use BinOp::*;
        let (E::Call(fid, args), E::Str(lit)) = (&a.kind, &b.kind) else {
            return None;
        };
        if !self.private_strings || !matches!(op, Eq | Ne | In | NotIn) || lit.len() > 32 {
            return None;
        }
        let (lo, hi) = ascii_masks(lit)?;
        let f = &self.fns[*fid as usize];
        let ([param], [arg]) = (f.params.as_slice(), args.as_slice()) else {
            return None;
        };
        if f.env.is_some()
            || f.inout != [false]
            || !f.body.stmts.is_empty()
            || self.t.shallow(arg.ty) != Ty::INT
        {
            return None;
        }
        let E::Cond(cond, yes, no) = &f.body.value.as_deref()?.kind else {
            return None;
        };
        let (E::Binary(Lt, i, len), E::Index(list, j), E::Str(default)) =
            (&cond.kind, &yes.kind, &no.kind)
        else {
            return None;
        };
        let (E::Builtin(Builtin::Len, xs), E::Global(g), TyKind::List(ty)) =
            (&len.kind, &list.kind, self.kind(list.ty))
        else {
            return None;
        };
        if self.t.shallow(ty) != Ty::STR
            || !matches!(xs.as_slice(), [x] if matches!(x.kind, E::Global(h) if h == *g))
            || !matches!(i.kind, E::Local(x) if x == *param)
            || !matches!(j.kind, E::Local(x) if x == *param)
        {
            return None;
        }
        let key = self.key(list.ty);
        let line = self.line(yes.span);
        let sentinel = self.lit(default);
        let value = self.expr(fx, arg);
        let p = self.stable(fx, value, arg.ty).c;
        let s = fx.tmp_plain("Str".into());
        // Negative indices retain the original get and its source location.
        fx.line(&format!("/* borrowed text predicate */ {s} = {p} < len_{key}(g{g}) ? get_{key}(g{g}, {p}, {line}) : {sentinel};"));
        let condition = match op {
            Eq | Ne if lit.len() == 1 => format!("rt_str_is_byte({s}, {})", lit.as_bytes()[0]),
            Eq | Ne => format!("str_eq({s}, {})", self.lit(lit)),
            _ => {
                format!("rt_in_mask({s}, {}, {lo}, {hi})", self.lit(lit))
            }
        };
        let not = if matches!(op, Ne | NotIn) { "!" } else { "" };
        let out = fx.tmp_plain("bool".into());
        fx.line(&format!("{out} = {not}{condition};"));
        Some(Val::b(out))
    }
}
