//! Closed scans may read only bounded integer/literal fields from a held split.
use thorn::{compile_to_c, diag::Source, Options};
fn selected(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("fields.th", src), Options { v1 })
        .unwrap()
        .contains("rt_word_fields(t")
}
#[test]
fn bounded_whitespace_proof() {
    for v1 in [false, true] {
        for src in [
            "row=\"42 19\"\np=row.split\nprint(int(p[0]),int(p[1]))\n",
            "row=\"get 99\"\np=row.split\nif \"get\"==p[0]:print(int(p[1]))\n",
            "row=\"a 4 23 8\"\np=row.split\nrow=\"other\"\nif p[0]!=\"b\":print(int(p[3]))\n",
        ] {
            assert!(selected(src, v1), "{src}");
        }
        for src in [
            "r=\"4 5\"\np=r.split\nprint(int(p[0]))\n",
            "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]),p)\n",
            "r=\"4 5\"\np=r.split\nz=p\nprint(int(p[0]),int(p[1]),z)\n",
            "r=\"4 5\"\np=r.split\np[0]=\"3\"\nprint(int(p[0]),int(p[1]))\n",
            "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]),int(p[-1]))\n",
            "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]),p.len)\n",
            "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]),int(p[4]))\n",
            "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]))\np=r.split\n",
            "r=\"4 5\"\np=r.split\nfor i in range(3):print(int(p[0]),int(p[1]))\n",
            "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]))\nprint([0].map{p[_]})\n",
        ] {
            assert!(!selected(src, v1), "{src}");
        }
    }
    assert!(!selected(
        "r=\"4 5\"\np=r.split\nprint(int(p[0])??0,int(p[1]))\n",
        true
    ));
    assert!(!selected(
        "r=\"4 5\"\np=r.split\nprint(int(p[0]),int(p[1]),p[4]??\"\")\n",
        true
    ));
}
