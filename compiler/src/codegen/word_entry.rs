//! Reuse the lookup in a guarded map-of-lists append. A split word used
//! only as this key need not become an owned string on every hit.
use super::*;
use TExprKind as E;

struct Entry<'a> {
    table: &'a TExpr,
    local: LocalId,
    condition: Option<&'a TExpr>,
    reads: Vec<&'a TExpr>,
    value: &'a TExpr,
    before: &'a [TStmt],
    after: &'a [TStmt],
}

fn plan<'a>(f: &'a TFn, word: LocalId, list: &'a TExpr, body: &'a TBlock) -> Option<Entry<'a>> {
    let [before @ .., TStmt::If(arms, None)] = body.stmts.as_slice() else {
        return None;
    };
    let [(guard, yes)] = arms.as_slice() else {
        return None;
    };
    if body.value.is_some() || yes.value.is_some() {
        return None;
    }
    let (absent, condition) = match &guard.kind {
        E::Or(left, right) => (left.as_ref(), Some(right.as_ref())),
        _ => (guard, None),
    };
    let E::Binary(BinOp::NotIn, key, table) = &absent.kind else {
        return None;
    };
    let E::Local(local) = table.kind else {
        return None;
    };
    let [TStmt::Expr(TExpr {
        kind: E::BuiltinMut(Builtin::Push, place, args),
        ..
    }), after @ ..] = yes.stmts.as_slice()
    else {
        return None;
    };
    let TPlaceKind::Index(base, write_key) = &place.kind else {
        return None;
    };
    let [value] = args.as_slice() else {
        return None;
    };
    let is_word = |e: &TExpr| matches!(e.kind, E::Local(id) if id==word);
    if !is_word(key)
        || !is_word(write_key)
        || !matches!(base.kind,TPlaceKind::Local(id) if id==local)
        || !matches!(value.kind, E::Int(_) | E::Local(_))
        || f.params.contains(&local)
    {
        return None;
    }

    // The map slot is valid only between the probe and the first push.
    // Admit pure checked expressions on the hit path but no calls, user
    // code, or mutation. Only these exact reads can use the saved slot.
    let mut uses = HashSet::from([
        std::ptr::from_ref(key.as_ref()),
        std::ptr::from_ref(write_key.as_ref()),
    ]);
    let mut reads = Vec::new();
    if let Some(test) = condition {
        let mut valid = true;
        visit_expr(test, &mut |node| {
            let Node::Expr(e) = node else {
                valid = false;
                return;
            };
            match &e.kind {
                E::Index(m, k) if matches!(m.kind,E::Local(id) if id==local) && is_word(k) => {
                    uses.insert(std::ptr::from_ref(k.as_ref()));
                    reads.push(e);
                }
                E::Local(_)
                | E::Int(_)
                | E::Bool(_)
                | E::Binary(..)
                | E::Unary(..)
                | E::Index(..)
                | E::Or(..)
                | E::And(..)
                | E::Truthy(_)
                | E::Builtin(Builtin::Len, _) => {}
                _ => valid = false,
            }
        });
        if !valid {
            return None;
        }
    }
    if !split_prefix::closed_binder(f, list, word, &uses) {
        return None;
    }
    Some(Entry {
        table,
        local,
        condition,
        reads,
        value,
        before,
        after,
    })
}

// Replacing a nonempty literal by one whitespace byte only changes
// delimiters. No expansion, no skipped evaluations of either argument.
fn delimiter(s: &TExpr) -> Option<(&TExpr, &str)> {
    let E::Builtin(Builtin::Replace, args) = &s.kind else {
        return None;
    };
    let [text, pattern, replacement] = args.as_slice() else {
        return None;
    };
    let (E::Str(needle), E::Str(space)) = (&pattern.kind, &replacement.kind) else {
        return None;
    };
    (!needle.is_empty() && matches!(space.as_bytes(), [b' ' | b'\t'..=b'\r']))
        .then_some((text, needle))
}

impl<'a> Gen<'a> {
    pub(super) fn word_entry_loop(
        &mut self,
        fx: &mut Fx<'a>,
        word: LocalId,
        list: &'a TExpr,
        s: &'a TExpr,
        body: &'a TBlock,
    ) -> Option<()> {
        if !self.private_strings {
            return None;
        }
        let p = plan(fx.f, word, list, body)?;
        let TyKind::Map(key, val) = self.kind(p.table.ty) else {
            return None;
        };
        let TyKind::List(item) = self.kind(val) else {
            return None;
        };
        if self.t.shallow(key) != Ty::STR || self.t.shallow(item) != Ty::INT {
            return None;
        }
        let k = self.key(p.table.ty);
        self.ensure(p.table.ty);
        if self.lazy_done.insert("rt_map_word".into()) {
            self.helpers += NEXT;
        }
        if self.lazy_done.insert(format!("word_entry_{k}")) {
            self.helpers += &fill(
                PROBE,
                &[
                    ("$M", &self.cty(p.table.ty)),
                    ("$K", &k),
                    ("$V", &self.cty(val)),
                ],
            );
        }

        let (text, sep) = delimiter(s).map_or((s, None), |(text, sep)| (text, Some(self.lit(sep))));
        let src = self.owned_tmp(fx, text);
        let first = sep.as_ref().map_or("-1".to_string(), |needle| {
            format!("str_find_bytes({src}, {needle}, 0)")
        });
        let extra = sep.as_deref().unwrap_or("NULL");
        let pos = fx.tmp_plain("int64_t".into());
        let cut = fx.tmp_plain("int64_t".into());
        let span = fx.tmp_plain("RtWord".into());
        let slot = fx.tmp_plain(format!("{} *", self.cty(val)));
        let write = fx.tmp_plain("bool".into());
        let map = fx.lv(p.local);
        fx.line(&format!(
            "/* borrowed split key */ {pos} = 0; {cut} = {first};"
        ));
        fx.line(&format!(
            "while (rt_map_word({src}, {extra}, &{cut}, &{pos}, &{span})) {{"
        ));
        fx.indent += 1;
        fx.loops.push(fx.frames.len());
        self.stmts(fx, p.before);
        fx.line(&format!(
            "{slot} = find_word_{k}({map}, {span}); {write} = !{slot};"
        ));
        if let Some(test) = p.condition {
            fx.line(&format!("if (!{write}) {{"));
            fx.indent += 1;
            fx.frames.push(vec![]);
            let old = fx.precomputed.len();
            for read in p.reads {
                fx.precomputed.push((read, format!("(*{slot})")))
            }
            let result = self.expr(fx, test);
            fx.precomputed.truncate(old);
            fx.line(&format!("{write} = {};", result.c));
            self.pop_frame(fx);
            fx.indent -= 1;
            fx.line("}");
        }
        fx.line(&format!("if ({write}) {{"));
        fx.indent += 1;
        let v = self.expr(fx, p.value);
        fx.line(&format!(
            "push_{}(writable_word_{k}(&{map}, {slot}, {src}, {span}), {});",
            self.key(val),
            v.c
        ));
        self.stmts(fx, p.after);
        fx.indent -= 1;
        fx.line("}");
        fx.loops.pop();
        fx.indent -= 1;
        fx.line("}");
        Some(())
    }
}

const NEXT: &str = r#"
/* Keep the next non-overlapping replace match as a hard end for the
   ordinary splitter. Match before skipping space: e.g., replace(" x"," "). */
static inline bool rt_map_word(Str src, Str extra, int64_t *cut, int64_t *pos, RtWord *w) {
    int64_t n = str_bytes(src), i = *pos;
    const char *p = str_ptr(src);
    while (i < n) {
        if (i == *cut) {
            i += str_bytes(extra);
            *cut = str_find_bytes(src, extra, i);
        } else if (rt_isspace((unsigned char)p[i])) ++i;
        else break;
    }
    if (i >= n) return false;
    int64_t j = rt_ws_end(p, i + 1, *cut < 0 ? n : *cut);
    w->p = p + i; w->n = j - i;
    *pos = j;
    return true;
}
"#;

const PROBE: &str = r#"
/* Nonempty borrowed key. Same hash, linear probing, tombstones and
   exact byte equality as find_$K. Never write through a shared map. */
static inline $V *find_word_$K($M m, RtWord w) {
    if (!m) return NULL;
    uint64_t h = rt_hash_bytes(w.p, w.n) | UINT64_C(1);
    for (uint64_t i = h & m->mask;; i = (i + 1) & m->mask) {
        int32_t j = m->idx[i];
        if (!j) return NULL;
        if (j > 0 && m->e[j-1].h == h) {
            Str key = m->e[j-1].k;
            if (str_bytes(key) == w.n && rt_bytes_eq(str_ptr(key), w.p, w.n))
                return &m->e[j-1].v;
        }
    }
}
static inline $V *writable_word_$K($M *p, $V *slot, Str src, RtWord w) {
    if (slot && (*p)->rc == 1) return slot;
    Str key = w.n == 1 ? str_char((unsigned char)w.p[0]) : rt_piece(src, w.p, w.n);
    $V *result = slot_$K(p, key);
    release_str(key);
    return result;
}
"#;
