//! Natural sort on plain integer pairs and triples only, never by a custom key.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(code: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("keys.th", code), Options { v1 })
        .unwrap()
        .contains("key_sort_")
}
#[test]
fn only_lexicographic_int_rows() {
    for v1 in [false, true] {
        for text in [
            "print([(2,3),(0,8)].sort)\n",
            "x=[(3,-2,1),(1,2,9)]\nprint(x.sort)\n",
            "print(range(8000).map{(_%200,_,1)}.sort[0])\n",
        ] {
            assert!(selected(text, v1), "{text}");
        }
        for text in [
            "print([3,1,2].sort)\n",
            "print([(3,0),(1,2)].sort{_[0]})\n",
            "print([(3,0.0),(1,2.0)].sort)\n",
            "print([(1,2,3,4),(4,3,2,1)].sort)\n",
            "print([(\"abc\",1),(\"def\",2)].sort)\n",
        ] {
            assert!(!selected(text, v1), "{text}");
        }
    }
}
