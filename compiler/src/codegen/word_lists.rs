//! Private lists of words from one immutable input. Only rearrangements, decimal
//! reads and immediate joined output observe the elements. Lists still use the
//! ordinary copy-on-write, indexing and slicing machinery; the slots are spans,
//! not independently managed Str values. Unknown consumers must keep normal lists.
use super::{
    Builtin as B, TBlock, TExpr, TExprKind as E, TFor, TPlaceKind, TProgram, TStmt, Ty, TyKind,
    TypeTable,
};

pub(super) fn prove(p: &TProgram) -> bool {
    let main = &p.fns[p.main as usize];
    let Some((TStmt::Assign(dst, split), rest)) = main.body.stmts.split_first() else {
        return false;
    };
    let E::Builtin(B::Split, args) = &split.kind else {
        return false;
    };
    if !p.globals.is_empty()
        || !matches!(dst.kind, TPlaceKind::Local(_))
        || !matches!(
            args.as_slice(),
            [TExpr {
                kind: E::Builtin(B::Stdin, _),
                ..
            }]
        )
    {
        return false;
    }
    let proof = Proof(&p.types, true);
    // No arbitrary calls. A range map can only capture approved values and
    // construct rows, never receive individual words as parameters.
    for (i, f) in p.fns.iter().enumerate() {
        if i == p.main as usize {
            continue;
        }
        if f.env.is_none()
            || !proof.words(f.ret)
            || !f.body.stmts.is_empty()
            || !f
                .params
                .iter()
                .all(|&id| p.types.shallow(f.locals[id as usize].1) == Ty::INT)
            || !f
                .body
                .value
                .as_deref()
                .is_some_and(|e| proof.repeated().expr(e))
        {
            return false;
        }
    }
    // Leave programs that don't print word lists to existing scalar readers.
    let print = |e: &TExpr| matches!(e.kind, E::Builtin(B::Print, _));
    (rest.iter().any(|s| matches!(s, TStmt::Expr(e) if print(e)))
        || main.body.value.as_deref().is_some_and(print))
        && rest.iter().all(|s| proof.stmt(s))
        && main.body.value.as_deref().is_none_or(|e| proof.expr(e))
}

pub(super) fn parsed(e: &TExpr) -> Option<&TExpr> {
    match &e.kind {
        E::Builtin(B::ToInt, args) if args.len() == 1 => Some(&args[0]),
        E::Convert(x, None) => Some(x),
        _ => None,
    }
}

// Parsing a span temporarily materializes its ordinary Str. Only admit
// one-time reads (headers, bounds, etc.), never a repeated parse in a
// loop or map body that would now allocate on every iteration.
struct Proof<'a>(&'a TypeTable, bool);
impl Proof<'_> {
    fn repeated(&self) -> Proof<'_> {
        Proof(self.0, false)
    }

    fn words(&self, ty: Ty) -> bool {
        matches!(self.0.kind(self.0.shallow(ty)),
            TyKind::List(el) if self.0.shallow(*el) == Ty::STR)
    }

    fn scalar(&self, ty: Ty) -> bool {
        matches!(self.0.shallow(ty), Ty::INT | Ty::BOOL)
    }

    fn block(&self, b: &TBlock) -> bool {
        b.stmts.iter().all(|s| self.stmt(s)) && b.value.as_deref().is_none_or(|e| self.expr(e))
    }

    fn stmt(&self, s: &TStmt) -> bool {
        match s {
            TStmt::Expr(e) => self.expr(e),
            TStmt::Assign(dst, e) | TStmt::Compound(dst, _, e) => {
                matches!(dst.kind, TPlaceKind::Local(_)) && self.expr(e)
            }
            TStmt::While(c, b) => self.repeated().expr(c) && self.repeated().block(b),
            TStmt::If(arms, last) => {
                arms.iter().all(|(c, b)| self.expr(c) && self.block(b))
                    && last.as_ref().is_none_or(|b| self.block(b))
            }
            TStmt::For(
                TFor::Range {
                    start, end, step, ..
                },
                b,
            ) => {
                self.expr(start)
                    && self.expr(end)
                    && step.as_ref().is_none_or(|e| self.expr(e))
                    && self.repeated().block(b)
            }
            TStmt::Break | TStmt::Continue => true,
            _ => false,
        }
    }

    fn word(&self, e: &TExpr) -> bool {
        let E::Index(xs, i) = &e.kind else {
            return false;
        };
        self.words(xs.ty) && matches!(xs.kind, E::Local(_) | E::Capture(_)) && self.expr(i)
    }

    fn expr(&self, e: &TExpr) -> bool {
        match &e.kind {
            E::Int(_) | E::Bool(_) | E::Unit => true,
            E::Local(_) | E::Capture(_) => self.0.shallow(e.ty) != Ty::STR,
            E::List(xs) => xs.is_empty() && self.words(e.ty),
            E::Unary(_, x) | E::Truthy(x) => self.expr(x),
            E::Binary(_, x, y) | E::And(x, y) | E::Or(x, y) => {
                self.scalar(x.ty) && self.scalar(y.ty) && self.expr(x) && self.expr(y)
            }
            E::Slice(xs, lo, hi) => {
                self.expr(xs)
                    && lo.as_deref().is_none_or(|x| self.expr(x))
                    && hi.as_deref().is_none_or(|x| self.expr(x))
            }
            E::Index(xs, i) => self.words(e.ty) && self.expr(xs) && self.expr(i),
            E::Builtin(B::Range | B::Len | B::Rev | B::Transpose, args) => {
                args.iter().all(|x| self.expr(x))
            }
            E::Builtin(B::MapF(_), args) => {
                let [range, closure] = args.as_slice() else {
                    return false;
                };
                let (E::Builtin(B::Range, bounds), E::MakeClosure(captures)) =
                    (&range.kind, &closure.kind)
                else {
                    return false;
                };
                bounds.iter().chain(captures).all(|x| self.expr(x))
            }
            E::Builtin(B::ToInt, _) | E::Convert(_, None) => {
                self.1 && self.0.shallow(e.ty) == Ty::INT && parsed(e).is_some_and(|x| self.word(x))
            }
            E::BuiltinMut(B::Push, p, args) => {
                self.words(p.ty)
                    && matches!(p.kind, TPlaceKind::Local(_))
                    && matches!(args.as_slice(), [x] if self.word(x))
            }
            E::Builtin(B::Print, args) => {
                let [arg] = args.as_slice() else {
                    return false;
                };
                let E::Builtin(B::Join, join) = &arg.kind else {
                    return false;
                };
                let xs = match join.as_slice() {
                    [xs]
                    | [xs, TExpr {
                        kind: E::Str(_), ..
                    }] => xs,
                    _ => return false,
                };
                self.words(xs.ty) && matches!(xs.kind, E::Local(_))
            }
            _ => false,
        }
    }
}

// Pack start and byte count while they fit. Otherwise store the complemented
// nonnegative start and recover the end by scanning the immutable token again.
// start < n <= INT64_MAX and token length >= 1 on both paths.
pub(super) const SPLIT: &str = r#"
static $L pieces_ws_$K(Str s) {
    const char *p = str_ptr(s);
    int64_t i = 0, n = str_bytes(s);
    $L words = NULL;
    while (i < n) {
        if (rt_isspace((unsigned char)p[i])) { ++i; continue; }
        int64_t j = rt_ws_end(p, i+1, n);
        int64_t ref = i <= INT32_MAX && j-i <= UINT32_MAX ? (i << 32) | (j-i) : -1-i;
        push_$K(&words, ref);
        i = j;
    }
    return words;
}
"#;

pub(super) const HELPERS: &str = r#"
static inline RtWord rt_input_word(int64_t ref) {
    const char *p = str_ptr(rt_stdin_cache);
    if (ref >= 0) return (RtWord){p + (ref >> 32), (uint32_t)ref};
    int64_t i = -1-ref;
    return (RtWord){p+i, rt_ws_end(p, i+1, str_bytes(rt_stdin_cache))-i};
}
static int64_t rt_input_int(int64_t ref, int line) {
    RtWord w = rt_input_word(ref);
    return rt_parse_int_piece(rt_stdin_cache, w.p, w.n, line);
}
static inline void print_input_word(int64_t ref) {
    RtWord w = rt_input_word(ref);
    if (w.n <= 16 && rt_out_len <= sizeof rt_out - 16) {
        rt_copy(rt_out + rt_out_len, w.p, w.n);
        rt_out_len += w.n;
    } else rt_write(w.p, (size_t)w.n);
}
"#;
