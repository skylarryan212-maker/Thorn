//! Prove the character itself never escapes its active direct string loop.
use thorn::{compile_to_c, diag::Source, Options};
fn chosen(src: &str, v1: bool) -> usize {
    compile_to_c(&mut Source::new("ord.th", src), Options { v1 })
        .unwrap()
        .matches("/* direct ordinal loop */")
        .count()
}
#[test]
fn ordinal_loop_gate() {
    for v1 in [false, true] {
        for text in [
            "for c in stdin:print(ord(c))\n",
            "s=stdin\nfor c in s:\n s=\"\"\n if ord(c)==65:continue\n print(ord(c))\n",
            "for c in stdin:\n if ord(c)==49:break\n",
        ] {
            assert_eq!(chosen(text, v1), 1, "{text}");
        }
        assert_eq!(
            chosen(
                "s=stdin\nfor c in s:print(ord(c))\nfor c in s:print(ord(c))\n",
                v1
            ),
            2
        );
        for text in [
            "for c in stdin:print(c,ord(c))\n",
            "for c in stdin:\n c=\"x\"\n print(ord(c))\n",
            "for c in stdin:print(ord(c),[1].map{ord(c)+_})\n",
            "for c in stdin:\n for x in range(5):print(ord(c))\n",
            "for c in stdin.chars:print(ord(c))\n",
            "for c in stdin:print(c)\n",
            "c=\"X\"\nfor c in stdin:print(ord(c))\nprint(ord(c))\n",
        ] {
            assert_eq!(chosen(text, v1), 0, "{text}");
        }
    }
}
