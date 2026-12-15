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

#[test]
fn split_only_row_binders() {
    fn borrows(text: &str, v1: bool) -> bool {
        compile_to_c(&mut Source::new("row.th", text), Options { v1 })
            .unwrap()
            .contains("rt_ordinal_span(t")
    }
    let base = "l=stdin.lines\nfor r in l[1:]:\n p=r.split\n if p[0]==\"key\":print(int(p[1]))\n";
    for v1 in [false, true] {
        assert!(borrows(base, v1));
        assert!(borrows(
            include_str!("../../tests/run/window_fields.th"),
            v1
        ));
        assert!(borrows(
            include_str!("../../tests/panic/window_fields.th"),
            v1
        ));
        for no in [
            format!("{base}print(r)\n"),
            format!("{base} print(r)\n"),
            format!("{base} r=\"other\"\n"),
            format!("{base} print([0].map{{r}})\n"),
            format!("{base} for r in [\"x\"]:print(1)\n"),
            format!("{base} print(p)\n"),
            format!("{base} p[0]=\"key\"\n"),
            base.replace("p[1]", "p[-1]"),
            base.replace("p[1]", "p[4]"),
            base.replace("p=r.split", "p=r.split(\" \")"),
        ] {
            assert!(!borrows(&no, v1), "{no}");
        }
        if v1 {
            assert!(!borrows(&base.replace("int(p[1])", "int(p[1])??0"), true));
        }
    }
}
