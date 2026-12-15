//! Collapse consecutive string-builder iterations in a delimiter scan.
//! Only the first guard and its literal tests are replayed. The unmodified
//! loop still binds the delimiter (or last character) and handles all exits.
use super::{
    visit_block, BinOp, Builtin, Fx, Gen, LocalId, Node, TBlock, TExpr, TExprKind as E, TPlace,
    TPlaceKind, TStmt, Ty, TypeTable,
};

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        E::Local(x) => Some(x),
        _ => None,
    }
}

fn single(stmt: &TStmt) -> Option<(&TExpr, &TBlock)> {
    let TStmt::If(arms, None) = stmt else {
        return None;
    };
    let [(cond, body)] = arms.as_slice() else {
        return None;
    };
    Some((cond, body))
}

/// A single plain non-effectful scalar read. In particular, no indexing,
/// inout arguments, arbitrary predicates, callbacks or checked arithmetic.
fn guard(t: &TypeTable, cond: &TExpr) -> Option<LocalId> {
    match &cond.kind {
        E::Local(x) if t.shallow(cond.ty) == Ty::BOOL => Some(*x),
        E::Truthy(x) if t.shallow(x.ty) == Ty::INT => local(x),
        E::Binary(BinOp::Eq | BinOp::Ne, x, k)
            if t.shallow(x.ty) == Ty::INT && matches!(k.kind, E::Int(_)) =>
        {
            local(x)
        }
        _ => None,
    }
}

fn append<'a>(t: &TypeTable, stmt: &'a TStmt, var: LocalId) -> Option<(LocalId, &'a TExpr)> {
    let TStmt::Compound(p, BinOp::Add, rhs) = stmt else {
        return None;
    };
    let TPlaceKind::Local(dst) = p.kind else {
        return None;
    };
    (t.shallow(p.ty) == Ty::STR && dst != var && local(rhs) == Some(var)).then_some((dst, rhs))
}

/// At a secondary 'if text: if c.isdigit: text+=c; continue' site, entry
/// proves every prior scalar guard was false (true always exits or continues).
/// Appending a digit leaves those guards false and the text nonempty.
fn digits<'a>(t: &TypeTable, body: &'a TBlock, var: LocalId) -> Option<&'a TExpr> {
    for stmt in &body.stmts {
        let (cond, action) = single(stmt)?;
        if guard(t, cond).is_some() && matches!(action.stmts.last(), Some(TStmt::Continue)) {
            continue;
        }
        let E::Truthy(text) = &cond.kind else {
            return None;
        };
        let (check, hit) = single(action.stmts.first()?)?;
        let E::Builtin(Builtin::IsDigit, args) = &check.kind else {
            return None;
        };
        let [add, TStmt::Continue] = hit.stmts.as_slice() else {
            return None;
        };
        let (dst, rhs) = append(t, add, var)?;
        return (local(text) == Some(dst)
            && matches!(args.as_slice(),[c] if local(c)==Some(var))
            && hit.value.is_none())
        .then_some(rhs);
    }
    None
}

pub(super) struct Run<'a> {
    guard: &'a TExpr,
    dst: LocalId,
    count: Option<LocalId>,
    stops: [u8; 2],
    digits: Option<&'a TExpr>,
}

pub(super) fn prove<'a>(t: &TypeTable, body: &'a TBlock, var: LocalId) -> Option<Run<'a>> {
    let (cond, action) = single(body.stmts.first()?)?;
    let state = guard(t, cond)?;
    let [TStmt::If(cases, Some(plain)), TStmt::Continue] = action.stmts.as_slice() else {
        return None;
    };
    if action.value.is_some() || plain.value.is_some() || !(1..=2).contains(&cases.len()) {
        return None;
    }
    let mut stops = [0; 2];
    for (i, (cond, _)) in cases.iter().enumerate() {
        let E::Binary(BinOp::Eq, c, s) = &cond.kind else {
            return None;
        };
        let E::Str(s) = &s.kind else { return None };
        if local(c) != Some(var) || s.len() != 1 || !s.is_ascii() {
            return None;
        }
        stops[i] = s.as_bytes()[0];
    }
    if cases.len() == 1 {
        stops[1] = stops[0];
    }
    let (dst, _) = append(t, plain.stmts.first()?, var)?;
    let count = match &plain.stmts[1..] {
        [] => None,
        [TStmt::Compound(p, BinOp::Add, one)]
            if t.shallow(p.ty) == Ty::INT && matches!(one.kind, E::Int(1)) =>
        {
            let TPlaceKind::Local(n) = p.kind else {
                return None;
            };
            if n == state {
                return None;
            }
            Some(n)
        }
        _ => return None,
    };
    // Exclude every way to replace the character, including temporary
    // writes through an inout argument and hidden pattern/loop binders.
    let mut stable = true;
    visit_block(body, &mut |node| match node {
        Node::Place(p) if matches!(p.kind,TPlaceKind::Local(x) if x==var) => stable = false,
        Node::Stmt(TStmt::For(..) | TStmt::Match(..))
        | Node::Expr(TExpr {
            kind: E::Match(..), ..
        }) => stable = false,
        _ => {}
    });
    stable.then(|| Run {
        guard: cond,
        dst,
        count,
        stops,
        digits: digits(t, body, var),
    })
}

pub(super) struct Active<'a> {
    var: LocalId,
    byte: String,
    digits: Option<(&'a TExpr, String, String, String)>,
}

impl<'a> Run<'a> {
    pub(super) fn start(
        self,
        g: &mut Gen<'a>,
        fx: &mut Fx<'a>,
        var: LocalId,
        src: &str,
        i: &str,
        w: &str,
    ) {
        if g.lazy_done.insert("text_run".into()) {
            g.helpers += include_str!("text_run.h");
        }
        let release = fx.tmp_plain("bool".into());
        let byte = fx.tmp_plain("unsigned char".into());
        let guard = g.expr(fx, self.guard).c;
        let dst = fx.lv(self.dst);
        let [a, b] = self.stops;
        let chars = self
            .count
            .map_or_else(|| "NULL".into(), |x| format!("&{}", fx.lv(x)));
        let binder = fx.lv(var);
        fx.line(&format!("/* checked delimiter run */ {release} = true;"));
        fx.line(&format!(
            "for ({i} = 0; {i} < str_bytes({src}); {i} += {w}) {{"
        ));
        fx.indent += 1;
        fx.line(&format!(
            "if ({guard}) {i} = rt_append_run({src}, {i}, &{dst}, {chars}, {a}, {b});"
        ));
        fx.line(&format!("{byte} = (unsigned char){src}->data[{i}];"));
        fx.line(&format!(
            "{w} = utf8_bounded_width({byte}, {src}->len - {i});"
        ));
        // One-byte strings are immortal. Keep the real binding, including
        // for escaped and captured values, and release all owned bindings.
        fx.line(&format!("if ({release}) release_str({binder});"));
        fx.line(&format!("{release} = {w} != 1;"));
        fx.line(&format!(
            "{binder} = {w} == 1 ? str_char({byte}) : str_new({src}->data + {i}, {w});"
        ));
        fx.text_run = Some(Active {
            var,
            byte,
            digits: self.digits.map(|e| (e, src.into(), i.into(), w.into())),
        });
    }
}

impl Fx<'_> {
    pub(super) fn scan_byte(&self, e: &TExpr) -> Option<&str> {
        let run = self.text_run.as_ref()?;
        (local(e) == Some(run.var)).then_some(&run.byte)
    }

    pub(super) fn append_scan_char(&mut self, p: &TPlace, e: &TExpr) -> Option<()> {
        let TPlaceKind::Local(x) = p.kind else {
            return None;
        };
        let byte = self.scan_byte(e)?;
        let run = self.text_run.as_ref()?;
        let dst = self.lv(x);
        let binder = self.lv(run.var);
        if let Some((_, src, i, w)) = run
            .digits
            .as_ref()
            .filter(|(site, ..)| std::ptr::eq(*site, e))
        {
            // A digit is exactly one ASCII byte. Bind the last digit, then
            // the proven continue moves to the next non-digit or the end.
            self.line(&format!(
                "{{ /* digit run */ int64_t end = {i} + 1;
                while (end < {src}->len && rt_is_digit((unsigned char){src}->data[end])) ++end;
                {w} = end - {i};
                sb_add(&{dst}, {src}->data + {i}, {w});
                {binder} = str_char((unsigned char){src}->data[end - 1]); }}"
            ));
        } else {
            self.line(&format!("if ({byte} < 128) rt_ch_add(&{dst}, (RtCh){{{byte}, NULL}}); else str_append(&{dst}, {binder});"));
        }
        Some(())
    }

    /// Prefix a just-cleared builder without throwing away its reusable
    /// space. Preserve a shared or immutable value via ordinary assignment.
    pub(super) fn reset_scan_char(&mut self, p: &TPlace, e: &TExpr) -> Option<()> {
        let TPlaceKind::Local(x) = p.kind else {
            return None;
        };
        if !self.appended.contains(&x) {
            return None;
        }
        let byte = self.scan_byte(e)?;
        let dst = self.lv(x);
        let binder = self.lv(self.text_run.as_ref()?.var);
        self.line(&format!("if ({byte} < 128 && {dst} && {dst}->rc == 1 && !{dst}->len && {dst}->cap > 0) {{
             {dst}->len=1; {dst}->ascii=1; {dst}->data[0]=(char){byte}; {dst}->data[1]=0; {dst}->hash=0;
         }} else {{ Str old = {dst}; {dst} = retain_str({binder}); release_str(old); }}"));
        Some(())
    }
}
