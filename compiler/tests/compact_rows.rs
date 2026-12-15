//! Borrow only ord-only row binders; specialize only private zero-row tables.
use thorn::{compile_to_c, diag::Source, Options};
fn emits(text: &str, v1: bool, marker: &str) -> bool {
    compile_to_c(&mut Source::new("rows.th", text), Options { v1 })
        .unwrap()
        .contains(marker)
}
#[test]
fn held_window_proof() {
    for v1 in [false, true] {
        let direct = "lines=stdin.lines\nfor row in lines[1:]:\n for ch in row:print(ord(ch))\n";
        let m = "rt_ordinal_span(";
        assert!(emits(direct, v1, m));
        for src in [
            format!("{direct}print(row)\n"),
            format!("{direct} row=\"change\"\n"),
            format!("{direct} print(row)\n"),
            format!("{direct} for other in row:print(ord(other))\n"),
            format!("{direct} for row in [\"x\"]:print(0)\n"),
            format!("{direct} print([0].map{{row}})\n"),
            direct.replace("ord(ch)", "ch,ord(ch)"),
            direct.replace("ord(ch)", "row,ord(ch)"),
            direct.replace("lines[1:]", "lines"),
        ] {
            assert!(!emits(&src, v1, m), "{src}");
        }
    }
}
#[test]
fn zero_row_proof() {
    for v1 in [false, true] {
        let base = "a=[0]*17\na+=[0]*17\nr=1\nprint(a[r*17+1])\n";
        let m = "rt_rows_get(";
        assert!(emits(base, v1, m));
        assert!(emits(&base.replace("[0]*17", "17*[0]"), v1, m));
        for src in [
            format!("{base}b=a\n"),
            format!("{base}print(a)\n"),
            format!("{base}a[7]+=1\n"),
            format!("{base}a+=[0]*18\n"),
            format!("{base}a=[1]*17\n"),
            format!("{base}a.push(1)\n"),
            base.replace("r*17+1", "r+1"),
            base.replace("r*17+1", "r*16+1"),
            base.replace("a+=[0]*17", "a+=[1]*17"),
            base.replace("a+=[0]*17", "a+=[0]*int(\"17\")"),
        ] {
            assert!(!emits(&src, v1, m), "{src}");
        }
        if v1 {
            assert!(!emits(&format!("{base}print(a[80]??0)\n"), true, m));
        }
    }
}
