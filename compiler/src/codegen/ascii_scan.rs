//! One checked byte lookup per comparison in small, read-only character
//! scans. Guard the outer source and one stable indexed string at run time.
//! Keep both the character value and every original index check.
use crate::ast::BinOp;
use crate::tir::{
    visit_block, Builtin, LocalId, Node, TBlock, TExpr, TExprKind as E, TPlaceKind, TStmt,
};
use crate::types::{Ty, TyKind, TypeTable};

/// A read-only character used as a key in a plain map/set membership test.
/// Any place (including an inout argument) may write the binder. Further
/// loops and pattern matches can bind locals without going through a place.
pub(super) fn table_lookup(t: &TypeTable, var: LocalId, body: &TBlock) -> bool {
    let mut stable = true;
    let mut found = false;
    visit_block(body, &mut |node| match node {
        Node::Place(p) if matches!(p.kind, TPlaceKind::Local(l) if l == var) => stable = false,
        Node::Stmt(TStmt::For(..) | TStmt::Match(..)) => stable = false,
        Node::Expr(e) => match &e.kind {
            E::Match(..) => stable = false,
            E::Binary(BinOp::In | BinOp::NotIn, key, map) => {
                found |= matches!(key.kind, E::Local(l) if l == var)
                    && matches!(map.kind, E::Local(_) | E::Global(_))
                    && matches!(t.kind(t.shallow(map.ty)), TyKind::Map(..) | TyKind::Set(_));
            }
            _ => {}
        },
        _ => {}
    });
    stable && found
}

/// A comparison between the loop variable and an indexed local string.
/// The other operand is a plain integer variable or literal: no calls, early
/// exits, mutation, or ordering hazards. Index bounds still require rt_index.
pub(super) fn pair<'a>(
    t: &TypeTable,
    var: LocalId,
    a: &'a TExpr,
    b: &'a TExpr,
) -> Option<(LocalId, &'a TExpr, &'a TExpr)> {
    let (local, access) = if matches!(a.kind,E::Local(v) if v==var) {
        (a, b)
    } else {
        (b, a)
    };
    if !matches!(local.kind,E::Local(v) if v==var) {
        return None;
    }
    let E::Index(base, index) = &access.kind else {
        return None;
    };
    let E::Local(pattern) = base.kind else {
        return None;
    };
    (pattern != var
        && t.shallow(base.ty) == Ty::STR
        && t.shallow(index.ty) == Ty::INT
        && matches!(index.kind, E::Local(_) | E::Int(_)))
    .then_some((pattern, index.as_ref(), access))
}

#[derive(Clone, Copy)]
pub(super) struct Scan {
    pub(super) pattern: LocalId,
    pub(super) final_only: bool,
}

/// The bounded scalar fragment cannot rebind either string, leave borrowed
/// temporaries or break the loop early. With repeated comparisons keep the
/// real binder up to date in case it has other reads. For a single dynamic
/// comparison require a closed binder, two distinct local strings and no
/// nested loops: load a byte at its use and bind only the last character.
pub(super) fn scan(t: &TypeTable, var: LocalId, src: &TExpr, body: &TBlock) -> Option<Scan> {
    let mut pattern = None;
    let mut ok = true;
    let mut comparisons = 0;
    let mut reads = 0;
    let mut nested = false;
    let mut variable_index = false;
    let mut cost = 0;
    visit_block(body, &mut |n| {
        cost += 1;
        if matches!(n,Node::Expr(e) if matches!(e.kind,E::Local(l) if l==var)) {
            reads += 1;
        }
        nested |= matches!(n, Node::Stmt(TStmt::While(..)));
        match n {
            Node::Stmt(
                TStmt::If(..)
                | TStmt::While(..)
                | TStmt::Assign(..)
                | TStmt::Compound(..)
                | TStmt::Continue,
            ) => {}
            Node::Place(p)
                if matches!(p.kind, TPlaceKind::Local(_))
                    && matches!(t.shallow(p.ty), Ty::INT | Ty::BOOL) => {}
            Node::Expr(e) => match &e.kind {
                E::Binary(BinOp::Eq | BinOp::Ne, a, b) => {
                    if let Some((l, idx, _)) = pair(t, var, a, b) {
                        variable_index |= matches!(idx.kind, E::Local(_));
                        if let Some(old) = pattern {
                            ok &= old == l;
                        }
                        pattern = Some(l);
                        comparisons += 1;
                    }
                }
                E::Int(_)
                | E::Bool(_)
                | E::Local(_)
                | E::Index(..)
                | E::Unary(..)
                | E::Binary(..)
                | E::And(..)
                | E::Or(..)
                | E::Truthy(_)
                | E::Builtin(Builtin::Len, _) => {}
                _ => ok = false,
            },
            _ => ok = false,
        }
    });
    let pattern = pattern?;
    let final_only = comparisons == 1
        && reads == 1
        && !nested
        && variable_index
        && matches!(src.kind,E::Local(l) if l!=pattern && l!=var);
    (ok && cost <= 96 && (comparisons >= 2 || final_only)).then_some(Scan {
        pattern,
        final_only,
    })
}

/// A read-only fallback walk followed by an advance and a guarded action:
///     while j > 0 && ch != key[j]: j = back[j-1]
///     if ch == key[j]:
///         j += 1
///         if j == stop: ...
///
/// Only called in a proved ASCII scan (stable strings, writes confined to
/// scalar locals). The action itself need not follow any particular pattern.
/// It may change j, but must leave stop and the fallback table invariant.
pub(super) struct Prefix<'a> {
    retreat: &'a [TStmt],
    hit: &'a TExpr,
    effect: &'a TBlock,
    state: LocalId,
    back: LocalId,
    stop: LocalId,
}

fn local(e: &TExpr) -> Option<LocalId> {
    match e.kind {
        E::Local(l) => Some(l),
        _ => None,
    }
}

fn single_if(stmt: &TStmt) -> Option<(&TExpr, &TBlock)> {
    let TStmt::If(arms, None) = stmt else {
        return None;
    };
    let [(test, arm)] = arms.as_slice() else {
        return None;
    };
    Some((test, arm))
}

pub(super) fn prefix<'a>(
    t: &TypeTable,
    fx: &super::Fx<'_>,
    var: LocalId,
    pattern: LocalId,
    body: &'a TBlock,
) -> Option<Prefix<'a>> {
    let [TStmt::While(test, retreat), advance] = body.stmts.as_slice() else {
        return None;
    };
    let E::And(positive, miss) = &test.kind else {
        return None;
    };
    let E::Binary(BinOp::Gt, j, zero) = &positive.kind else {
        return None;
    };
    let state = local(j)?;
    let compares = |e: &TExpr, op: BinOp| {
        matches!(&e.kind, E::Binary(actual, a, b)
            if *actual == op && pair(t, var, a, b).is_some_and(|(p, i, _)| p == pattern && local(i) == Some(state)))
    };
    if !matches!(zero.kind, E::Int(0)) || !compares(miss, BinOp::Ne) {
        return None;
    }
    let [TStmt::Assign(dst, next)] = retreat.stmts.as_slice() else {
        return None;
    };
    let E::Index(list, index) = &next.kind else {
        return None;
    };
    let back = local(list)?;
    let E::Binary(BinOp::Sub, i, one) = &index.kind else {
        return None;
    };
    if !matches!(dst.kind, TPlaceKind::Local(l) if l == state)
        || local(i) != Some(state)
        || !matches!(one.kind, E::Int(1))
        || !fx.narrow.contains(&back)
        || fx.rows.widths.contains_key(&back)
    {
        return None;
    }
    let (hit, matched) = single_if(advance)?;
    let [TStmt::Compound(dst, BinOp::Add, step), action] = matched.stmts.as_slice() else {
        return None;
    };
    if !compares(hit, BinOp::Eq)
        || !matches!(dst.kind, TPlaceKind::Local(l) if l == state)
        || !matches!(step.kind, E::Int(1))
        || body.value.is_some()
        || retreat.value.is_some()
        || matched.value.is_some()
    {
        return None;
    }
    let (test, effect) = single_if(action)?;
    let E::Binary(BinOp::Eq, i, bound) = &test.kind else {
        return None;
    };
    let stop = local(bound)?;
    if local(i) != Some(state)
        || effect.value.is_some()
        || state == stop
        || fx.inout.contains(&state)
        || fx.inout.contains(&stop)
    {
        return None;
    }
    let mut stable = true;
    visit_block(effect, &mut |n| {
        if matches!(n, Node::Place(p) if matches!(p.kind, TPlaceKind::Local(l) if l == stop)) {
            stable = false;
        }
    });
    stable.then_some(Prefix {
        state,
        back,
        stop,
        retreat: &body.stmts[..1],
        hit,
        effect,
    })
}

impl<'a> Prefix<'a> {
    /// One packed word per ASCII byte. A mismatch at state zero stays at
    /// zero. At a positive state it is exactly an earlier transition for
    /// the same byte, provided the checked fallback is strictly smaller.
    /// Stop *before* an unproved access or a state that could run the action.
    /// Each result fits four bits (0..=8); shifts range from 0 through 28.
    pub(super) fn prepare(&self, fx: &mut super::Fx<'_>, src: &str, key: &str) {
        let back = fx.lv(self.back);
        let stop = fx.lv(self.stop);
        fx.line("/* packed ASCII fallback transitions */");
        // At zero a mismatch does nothing except binding the character.
        // Skip leading misses, but still visit the last byte if all miss.
        // Keep pointer subtraction representable on smaller hosts.
        let j = fx.lv(self.state);
        fx.line("int64_t first = 0;");
        fx.line(&format!(
            "if ({j} == 0 && {src}->len >= 1024 && {src}->len <= PTRDIFF_MAX && {key}->len > 0) {{"
        ));
        fx.indent += 1;
        fx.line(&format!("const char *pos = memchr({src}->data, (unsigned char){key}->data[0], (size_t){src}->len);"));
        fx.line(&format!(
            "first = pos ? pos - {src}->data : {src}->len - 1;"
        ));
        fx.indent -= 1;
        fx.line("}");
        fx.line("uint32_t moves[128]; int depth = 0;");
        fx.line(&format!(
            "if ({src}->len >= 1024 && {key}->len > 0 && {stop} > 1) {{"
        ));
        fx.indent += 1;
        fx.line("memset(moves, 0, sizeof moves);");
        fx.line(&format!("moves[(unsigned char){key}->data[0]] = 1;"));
        fx.line(&format!("for (depth = 1; depth < 8 && depth < {key}->len && depth + 1 < {stop} && depth <= {back}.len; ++depth) {{"));
        fx.indent += 1;
        fx.line(&format!(
            "int64_t prev = rt_narrow_get(&{back}, depth - 1, 0);"
        ));
        fx.line("if ((uint64_t)prev >= (uint64_t)depth) break;");
        fx.line("for (int b = 0; b < 128; ++b) {");
        fx.indent += 1;
        fx.line(&format!("uint32_t next = b == (unsigned char){key}->data[depth] ? (uint32_t)depth + 1 : (moves[b] >> (4 * prev)) & 15u;"));
        fx.line("moves[b] |= next << (4 * depth);");
        fx.indent -= 1;
        fx.line("}");
        fx.indent -= 1;
        fx.line("}");
        fx.indent -= 1;
        fx.line("}");
    }

    /// Leave the actual while statement and its source locations intact.
    /// If it exits with a positive state, the checked comparison succeeded:
    /// repeating that lookup is redundant. For zero *or negative* states
    /// the loop condition short-circuited, so do the original check.
    pub(super) fn step(
        self,
        g: &mut super::Gen<'a>,
        fx: &mut super::Fx<'a>,
        byte: &str,
    ) -> &'a TBlock {
        let j = fx.lv(self.state);
        fx.line(&format!("if ((uint64_t){j} < (uint64_t)depth) {{ {j} = (moves[{byte}] >> (4 * {j})) & 15u; continue; }}"));
        g.stmts(fx, self.retreat);
        fx.line(&format!("if ({j} <= 0) {{"));
        fx.indent += 1;
        let hit = g.expr(fx, self.hit);
        fx.line(&format!("if (!{}) continue;", hit.c));
        fx.indent -= 1;
        fx.line("}");
        // The successful check proves j < key.len <= INT64_MAX.
        // This also covers valid negative offsets: do not normalize j.
        let stop = fx.lv(self.stop);
        fx.line(&format!("if (++{j} != {stop}) continue;"));
        self.effect
    }
}
