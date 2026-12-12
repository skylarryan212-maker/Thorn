//! The input itself stays eager; only a bounded header and each current row
//! are materialized, and only with a whole-function proof of closed use.
use thorn::{compile_to_c, diag::Source, Options};
fn uses_window(code: &str, v1: bool) -> bool {
    let c = compile_to_c(&mut Source::new("line_window.th", code), Options { v1 }).unwrap();
    c.contains("/* held line windows */")
}
#[test]
fn uses_closed_windows() {
    for v1 in [false, true] {
        for src in [
            "l=stdin.lines\nfor x in l[1:]:print(x)\n",
            "l=stdin.lines\nn=int(l[0])\nfor x in l[1:n+1]:print(x)\nfor y in l[n+1:]:print(y)\n",
            "s=stdin\nl=s.lines\ns=\"new\"\nfor x in l[-4:-1]:print(x)\nprint(l[1])\n",
            "l=stdin.lines\nfor x in l[1:int(l[0])+1]:print(x)\n",
        ] {
            assert!(uses_window(src, v1), "{src}");
        }
    }
}
#[test]
fn rejects_other_observers() {
    for v1 in [false, true] {
        for src in [
            "l=stdin.lines\nprint(l.len)\nfor x in l[1:]:print(x)\n",
            "l=stdin.lines\ncopy=l\nfor x in l[1:]:print(x)\nprint(copy)\n",
            "l=stdin.lines\nfor x in l[1:]:l.push(x)\n",
            "l=stdin.lines\nl[0]=\"replaced\"\nfor x in l[1:]:print(x)\n",
            "l=stdin.lines\nfor x in l[1:]:print(l[-1])\n",
            "l=stdin.lines\nfor x in l[1:]:print(l[8])\n",
            "l=stdin.lines\nfor x in l[1:]:print(l[int(x)])\n",
            "l=stdin.lines\nfor x in l[1:]:print(x)\nprint(l.map{_.len})\n",
            "l=stdin.lines\nfor i in range(2):\n for x in l[1:]:print(x)\n",
            "l=stdin.lines\nfor x in l[1:]:print(x)\nprint([2].map{l[_]})\n",
        ] {
            assert!(!uses_window(src, v1), "{src}");
        }
    }
    assert!(!uses_window(
        "f(&xs)=xs.push(\"extra\")\nl=stdin.lines\nf(&l)\nfor x in l[1:]:print(x)\n",
        true
    ));
}
