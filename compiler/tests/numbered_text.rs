//! Only enumerate a fresh text decomposition directly. The source remains
//! an eager value, not an incremental stdin reader.
use thorn::{compile_to_c, diag::Source, Options};

fn selected(s: &str, v1: bool) -> bool {
    let c = compile_to_c(&mut Source::new("numbered.th", s), Options { v1 }).unwrap();
    assert!(!c.contains("rt_stdin_next_line(&"));
    assert!(!c.contains("rt_stdin_next_ws(&"));
    c.contains("/* numbered text pieces */")
}

#[test]
fn direct_numbered_text() {
    for v1 in [false, true] {
        for parts in [
            "lines",
            "words",
            "chars",
            "split",
            "split(\"|\")",
            "split(d)",
        ] {
            let code = format!("d=\"::\"\nfor i,s in stdin.{parts}.enumerate:print(i,s)\n");
            assert!(selected(&code, v1), "{code}");
        }
    }
}

#[test]
fn real_lists_still_materialize() {
    for v1 in [false, true] {
        for code in [
            "a=stdin.lines\nfor i,w in a.enumerate:print(i,w)\nprint(a)\n",
            "for i,w in stdin.lines[1:].enumerate:print(i,w)\n",
            "for i,w in \"a b\".split.enumerate:print(i,w)\n",
            "for i,w in stdin.lines.rev.enumerate:print(i,w)\n",
            "for i,w in [1,2].enumerate:print(i,w)\n",
            "a=stdin.split.enumerate\nprint(a)\n",
            "for w in stdin.words:print(w)\n",
        ] {
            assert!(!selected(code, v1), "{code}");
        }
    }
}
