//! An opted-in, source-level debugger. Record points from checked Thorn spans,
//! not line numbers guessed from compiler-generated C or a second parser.
use super::*;
use crate::diag::Span;
use std::cell::Cell;
use std::path::Path;

pub(super) struct Breakpoint {
    line: usize,
    emitted: Cell<bool>,
}

/// A debugger session owns stdin and the current thread. Do not silently run a
/// different entry, steal the program's input, or instrument real-time kernels.
pub fn generate_debug(
    p: TProgram,
    src: &Source,
    root: &Path,
    location: &str,
) -> Result<String, String> {
    let (path, line) = location
        .rsplit_once(':')
        .and_then(|(s, n)| Some((Path::new(s), n.parse::<usize>().ok()?)))
        .filter(|(s, n)| !s.is_absolute() && *n > 0)
        .ok_or("expected a project-relative breakpoint, e.g. src/main.th:3")?;
    let file = src
        .files()
        .iter()
        .find(|f| f.disk_path.strip_prefix(root) == Ok(path))
        .ok_or_else(|| format!("no loaded project source for breakpoint {location}"))?;
    if line > file.text.lines().count() {
        return Err(format!("breakpoint outside source: {location}"));
    }
    for f in &p.fns {
        if f.no_alloc {
            return Err("source debugging is not available for no_alloc programs".into());
        }
        let mut unsupported = false;
        visit_block(&f.body, &mut |node| {
            if let Node::Expr(e) = node {
                unsupported |=
                    is_stdin(e) || matches!(e.kind, TExprKind::Builtin(Builtin::Task(_), _));
            }
        });
        if unsupported {
            return Err("source debugging requires a single-threaded application without stdin (reserved for debugger commands)".into());
        }
    }
    let mark = Breakpoint {
        line: file.first_line as usize + line - 1,
        emitted: Cell::new(false),
    };
    let c = emit(p, src, None, Some(&mark), None);
    if !mark.emitted.get() {
        return Err(format!(
            "no executable breakpoint at {location}; choose a statement in a called function"
        ));
    }
    Ok(c)
}

pub(super) fn frame(f: &TFn) -> String {
    let name = f
        .name
        .strip_prefix("f_")
        .and_then(|s| s.rsplit_once('_').map(|(name, _)| name))
        .unwrap_or(&f.name);
    format!("    ThornFrame td_frame __attribute__((cleanup(td_leave))) = {{td_top, \"{}\", 0}};\n    td_top = &td_frame;\n", c_escape(name))
}

/// A single statement can lower to many C operations. Stop once at its
/// first checked expression, before evaluating it. Synthetic jumps such as
/// bare `break` have no expression span; never invent a source position.
pub(super) fn statement(s: &TStmt) -> Option<Span> {
    let expr = match s {
        TStmt::Expr(e)
        | TStmt::Assign(_, e)
        | TStmt::Compound(_, _, e)
        | TStmt::Return(Some(e))
        | TStmt::Match(e, _) => e,
        // Reached once per condition evaluation, not just on loop entry.
        TStmt::While(..) => return None,
        TStmt::If(arms, _) => &arms.first()?.0,
        TStmt::For(header, _) => match header {
            TFor::Range { end, .. } => end,
            TFor::List { list, .. } | TFor::Enumerate { list, .. } => list,
            TFor::Str { s, .. } => s,
            TFor::Keys { map, .. } | TFor::Items { map, .. } => map,
            TFor::Set { set, .. } => set,
        },
        TStmt::Break | TStmt::Continue | TStmt::Return(None) => return None,
    };
    Some(expr.span)
}

impl Gen<'_> {
    pub(super) fn debug_point(&self, fx: &mut Fx<'_>, span: Span) {
        let Some(mark) = self.breakpoint else { return };
        if span.hi <= span.lo {
            return;
        }
        let file = self.src.file_of(span.lo);
        let line = self.line(span);
        let selected = line == mark.line;
        if selected {
            mark.emitted.set(true);
        }
        let text: String = file
            .line_text(line + 1 - file.first_line as usize)
            .trim()
            .chars()
            .take(180)
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        fx.line(&format!(
            "td_point(&td_frame, {line}, {selected}, \"{}\");",
            c_escape(&text)
        ));
    }
}
