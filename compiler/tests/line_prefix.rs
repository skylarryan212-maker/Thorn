//! While-loop header reads may grow a prefix before a closed slice loop.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(source: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("prefix.th", source), Options { v1 })
        .unwrap()
        .contains("static void line_prefix_")
}
#[test]
fn dynamic_line_prefix() {
    for v1 in [false, true] {
        let start = "l=stdin.lines\ni=1\n";
        let body = "while l[i]!=\"end\":\n print(l[i])\n i+=1\n";
        let tail = "for x in l[i+1:]:print(x)\n";
        assert!(selected(&format!("{start}{body}{tail}"), v1));
        for rest in [
            "print(l)",
            "l[0]=\"x\"",
            "saved=l",
            "print(l[i])",
            "l.push(\"x\")",
            "for r in l:print(r)",
            "print([i].map{l[_]})",
        ] {
            assert!(
                !selected(&format!("{start}{body}{tail}{rest}\n"), v1),
                "{rest}"
            );
        }
        assert!(!selected(&format!("{start}{tail}{body}"), v1));
        assert!(!selected(
            &format!("{start}while l[i+1]!=\"end\":i+=1\n{tail}"),
            v1
        ));
        assert!(!selected(
            &format!("{start}while l[i]!=\"end\":\n for b in l[i]:print(b)\n i+=1\n{tail}"),
            v1
        ));
    }
    assert!(!selected(
        "l=stdin.lines\ni=0\nwhile (l[i]??\"end\")!=\"end\":i+=1\nfor x in l[i:]:print(x)\n",
        true
    ));
}
