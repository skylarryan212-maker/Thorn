//! A borrowed word cannot escape the one iteration that holds the input block.
use thorn::{compile_to_c, diag::Source, Options};
fn chosen(src: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("stream_word.th", src), Options { v1 })
        .unwrap()
        .contains("/* borrowed input word */")
}
#[test]
fn only_closed_scalar_consumers() {
    for v1 in [false, true] {
        for src in [
            "t=0\nfor x in stdin.split:t+=int(x)\nprint(t)\n",
            "for x in stdin.split:\n if x==\"end\":break\n print(int(x))\n",
            "for x in stdin.split[1:]:\n if \"ok\"!=x:print(x==\"y\")\n",
            "for x in stdin.split:\n if x==\"!\":continue\n if int(x)>0:print(int(x))\n",
        ] {
            assert!(chosen(src, v1), "{src}");
        }
        for src in [
            "for x in stdin.lines:print(int(x))\n",
            "for x in stdin.split:print(x)\n",
            "for x in stdin.split:print(x.len,x==\"x\")\n",
            "for x in stdin.split:print(int(x,16))\n",
            "for x in stdin.split:\n y=x\n print(y,int(x))\n",
            "for x in stdin.split:\n x=\"0\"\n print(int(x))\n",
            "for x in stdin.split:print([1].map{int(x)+_})\n",
            "for x in stdin.split:\n for i in range(2):print(int(x))\n",
            "for x in stdin.split:print(int(x))\nprint(stdin.len)\n",
            "for x in stdin.split:print(x==\"abc\",x==stdin)\n",
            "for x in stdin.split:\n if x==\"!\":break\n print(x[0])\n",
            "z=\"x\"\nfor x in stdin.split:print(x==z)\n",
        ] {
            assert!(!chosen(src, v1), "{src}");
        }
    }
    assert!(!chosen("for x in stdin.split:print(int(x)??0)\n", true));
}
