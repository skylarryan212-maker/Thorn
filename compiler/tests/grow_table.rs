//! A closed local may append fixed zero blocks without materializing
//! temporary lists. Reassignments remain repeat initializers; other uses decline.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("grow.th", src), Options { v1 })
        .unwrap()
        .contains("rt_narrow_extend_zero(&v")
}
#[test]
fn fixed_append_proof() {
    for v1 in [false, true] {
        for body in ["a+=[0]*26", "a+=4*[0]", "a+=[0]*1024\na[2]=123\na+=[0]*1"] {
            let src = format!("a=[0]*2\n{body}\nprint(a.len,a[-1])\n");
            assert!(selected(&src, v1), "{src}");
        }
        for body in [
            "a+=[-1]*2",
            "a+=[0]*0",
            "a+=[0]*2048",
            "n=2\na+=[0]*n",
            "b=a\na+=[0]*8",
            "a+=[0]*8\na.push(12)",
            "a+=[0]*8\nprint(a)",
            "a+=[0]*8\na=[1,2]",
            "a+=[0]*8\na+=a",
            "a+=[0]*8\nfor i in a:print(i)",
        ] {
            let src = format!("a=[0]*2\n{body}\nprint(a.len,a[-1])\n");
            assert!(!selected(&src, v1), "{src}");
        }
    }
    assert!(!selected("a=[0]*4\na+=[0]*4\nprint(a[9]??-1)\n", true));
}
