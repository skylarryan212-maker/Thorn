//! Only repeated ASCII indexed comparisons with a private counted local.
use thorn::{compile_to_c, diag::Source, Options};
fn count(src: &str, v1: bool) -> usize {
    compile_to_c(&mut Source::new("predicate.th", src), Options { v1 })
        .unwrap()
        .matches("checked predicate count")
        .count()
}
#[test]
fn plain_local_guards_only() {
    for v1 in [false, true] {
        let yes="n=0\nm=0\np=\"ab\"\nfor ch in \"abc\":\n if ch==p[0]:n+=1\n if p[1]!=ch:m+=1\nprint(n,m)\n";
        assert_eq!(count(yes, v1), 2);
        for src in [
            "n=0\nfor i in range(100):\n if i<50:n+=1\nprint(n)\n",
            "n=0\ns=\"test\"\nfor ch in s:\n if ch==s[0]:n+=1\nprint(n)\n",
            "n=0\np=\"ab\"\nfor ch in \"abc\":\n if ch==p[0]:n+=2\n if ch==p[1]:n+=3\nprint(n)\n",
            "n=0\np=\"ab\"\nfor ch in \"abc\":\n if ch==p[0]:n+=1\n else:n+=2\n if ch==p[1]:n+=3\nprint(n)\n",
            "n=0\np=\"ab\"\nfor ch in \"abc\":\n if ch==p[0]:n+=1\n if ch==p[1]:break\nprint(n)\n"
        ] {assert_eq!(count(src,v1),0,"{src}");}
    }
    assert_eq!(count("f(&n)=\n p=\"ab\"\n for ch in \"abc\":\n  if ch==p[0]:n+=1\n  if p[1]!=ch:n+=1\n n\nn=0\nprint(f(&n))\n",true),0);
}
